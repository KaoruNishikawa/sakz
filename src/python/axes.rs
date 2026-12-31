//! `Axes`, and the plots added to them.

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyString, PyTuple};

use crate::axes::{Aspect, Axes};
use crate::axis::AxisName;
use crate::legend::LegendLocation;
use crate::projection::Rotation;
use crate::style::{Color, Colormap, Dash, LineFormat, Marker, Steps};
use crate::text::Label;
use crate::transform::Scale;
use crate::{
    Bar, Bar3D, BarOrientation, Bins, BoxPlot, BoxPlot3D, Contour, Contour3D, ContourStyle,
    Heatmap, Heatmap3D, Histogram, Histogram3D, HistogramStyle, Levels, Line, Mesh, Quiver,
    Quiver3D, Scatter, Statistic, Streamplot, Streamplot3D, Surface, Whiskers,
};

use super::args::{
    apply, check_alpha, check_len, check_not_negative, colors_for, edge_arg, parse,
    parse_fontweight, parse_linestyle, parse_marker, per_axis, style_label, texts, AspectArg,
    ColorArg, ColorsArg, Floats, Limits, NumberArg, PositionsArg, TextArg,
};
use super::artists::{
    ArtistRef, PyBar, PyBar3D, PyBoxPlot, PyBoxPlot3D, PyContour, PyContour3D, PyHeatmap,
    PyHeatmap3D, PyHistogram, PyHistogram3D, PyLine, PyMesh, PyQuiver, PyQuiver3D, PyScatter,
    PyStreamplot, PyStreamplot3D, PySurface,
};
use super::figure::PyFigure;

/// The keyword arguments `bar` and `barh` share, checked.
struct BarArgs {
    thickness: f64,
    base: Option<NumberArg>,
    offset: f64,
    pub(super) color: Option<ColorsArg>,
    edgecolor: Option<ColorArg>,
    pub(super) linewidth: Option<f64>,
    pub(super) alpha: Option<f64>,
    pub(super) label: Option<TextArg>,
    pub(super) zorder: Option<f64>,
}

/// The `bins` of `histogram`: a number of bins, or their edges.
#[derive(FromPyObject)]
enum BinsArg {
    Count(i64),
    Edges(Floats),
}

impl BinsArg {
    /// The bins given as `name`, checked, spaced evenly on `scale` if given
    /// as a number.
    fn to_bins(&self, name: &str, scale: Option<Scale>) -> PyResult<Bins> {
        match self {
            BinsArg::Count(count) => match usize::try_from(*count) {
                Ok(count) if count > 0 => Ok(Bins::Count {
                    count,
                    scale: scale.unwrap_or_default(),
                }),
                _ => Err(PyValueError::new_err(format!(
                    "{name} must be at least 1, got {count}"
                ))),
            },
            BinsArg::Edges(Floats(edges)) => {
                if edges.len() < 2 {
                    return Err(PyValueError::new_err(format!(
                        "{name} must have at least 2 edges, got {}",
                        edges.len()
                    )));
                }
                if !edges.iter().all(|e| e.is_finite()) || !edges.windows(2).all(|w| w[0] < w[1]) {
                    return Err(PyValueError::new_err(format!(
                        "the edges of {name} must be finite and increase"
                    )));
                }
                Ok(Bins::Edges(edges.clone()))
            }
        }
    }
}

/// How far the whiskers of a box plot reach: a number of interquartile
/// ranges, `"extremes"`, or two percentiles.
#[derive(FromPyObject)]
enum WhiskersArg {
    InterquartileRange(f64),
    Name(String),
    Percentiles((f64, f64)),
}

impl WhiskersArg {
    fn to_whiskers(&self) -> PyResult<Whiskers> {
        match *self {
            WhiskersArg::InterquartileRange(reach) if reach.is_finite() && reach >= 0.0 => {
                Ok(Whiskers::InterquartileRange(reach))
            }
            WhiskersArg::InterquartileRange(reach) => Err(PyValueError::new_err(format!(
                "whiskers must reach a number of interquartile ranges of at least 0, got {reach}"
            ))),
            WhiskersArg::Name(ref name) if name == "extremes" => Ok(Whiskers::Extremes),
            WhiskersArg::Name(ref name) => Err(PyValueError::new_err(format!(
                "'{name}' is not a valid reach of whiskers; use a number of interquartile \
                 ranges, 'extremes', or (low, high) percentiles"
            ))),
            WhiskersArg::Percentiles((low, high))
                if (0.0..=100.0).contains(&low) && (0.0..=100.0).contains(&high) && low <= high =>
            {
                Ok(Whiskers::Percentiles(low, high))
            }
            WhiskersArg::Percentiles((low, high)) => Err(PyValueError::new_err(format!(
                "whisker percentiles must be within 0..100 with low <= high, got ({low}, {high})"
            ))),
        }
    }
}

/// How many points apart the lines of a mesh are: one stride along both
/// axes, or one along x and one along y.
#[derive(FromPyObject)]
enum StridesArg {
    Both(i64),
    Each((i64, i64)),
}

impl StridesArg {
    fn to_strides(&self) -> PyResult<(usize, usize)> {
        let (x, y) = match *self {
            StridesArg::Both(stride) => (stride, stride),
            StridesArg::Each(strides) => strides,
        };
        match (usize::try_from(x), usize::try_from(y)) {
            (Ok(x), Ok(y)) if x > 0 && y > 0 => Ok((x, y)),
            _ => Err(PyValueError::new_err(format!(
                "strides must be at least 1, got ({x}, {y})"
            ))),
        }
    }
}

/// Sets of values in `data`: a sequence of them, or one set alone.
fn datasets(data: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<f64>>> {
    if let Ok(sets) = data.extract::<Vec<Floats>>() {
        return Ok(sets.into_iter().map(|set| set.0).collect());
    }
    match data.extract::<Floats>() {
        Ok(Floats(values)) => Ok(vec![values]),
        Err(_) => Err(PyTypeError::new_err(
            "data must be a set of values, or a sequence of sets of values",
        )),
    }
}

/// The data of `boxplot`: `(data)` or `(positions, data)`, or `(x, y, data)`
/// for a 3D box plot.
enum BoxPlotData {
    Flat {
        positions: PositionsArg,
        datasets: Vec<Vec<f64>>,
    },
    Grid {
        x: PositionsArg,
        y: PositionsArg,
        datasets: Vec<Vec<Vec<f64>>>,
    },
}

impl BoxPlotData {
    fn from_args(args: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        match args.as_slice() {
            [data] => {
                let datasets = datasets(data)?;
                let positions = (0..datasets.len()).map(|i| i as f64).collect();
                Ok(BoxPlotData::Flat {
                    positions: PositionsArg::Values(Floats(positions)),
                    datasets,
                })
            }
            [positions, data] => {
                let positions: PositionsArg = positions.extract()?;
                let datasets = datasets(data)?;
                if positions.len() != datasets.len() {
                    return Err(PyValueError::new_err(format!(
                        "positions and data must have the same length, got {} and {}",
                        positions.len(),
                        datasets.len()
                    )));
                }
                Ok(BoxPlotData::Flat {
                    positions,
                    datasets,
                })
            }
            [x, y, data] => {
                let (x, y): (PositionsArg, PositionsArg) = (x.extract()?, y.extract()?);
                let rows: Vec<Bound<'_, PyAny>> =
                    data.try_iter()
                        .and_then(|rows| rows.collect())
                        .map_err(|_| PyTypeError::new_err("data must have a row for each y"))?;
                let datasets = rows.iter().map(datasets).collect::<PyResult<Vec<_>>>()?;
                if datasets.len() != y.len() {
                    return Err(PyValueError::new_err(format!(
                        "data must have a row for each y: {} rows, got {}",
                        y.len(),
                        datasets.len()
                    )));
                }
                if let Some((j, row)) = datasets
                    .iter()
                    .enumerate()
                    .find(|(_, r)| r.len() != x.len())
                {
                    return Err(PyValueError::new_err(format!(
                        "each row of data must have a set of values for each x: {}, got {} in row {j}",
                        x.len(),
                        row.len()
                    )));
                }
                Ok(BoxPlotData::Grid { x, y, datasets })
            }
            _ => Err(PyTypeError::new_err(format!(
                "boxplot takes (data), (positions, data) or (x, y, data), got {} arrays",
                args.len()
            ))),
        }
    }
}

/// The data of `histogram`: `(values)`, or `(x, y)` for a 3D histogram.
enum HistogramData {
    Values(Vec<f64>),
    Points { x: Vec<f64>, y: Vec<f64> },
}

impl HistogramData {
    fn from_args(args: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        match args.as_slice() {
            [values] => Ok(HistogramData::Values(values.extract::<Floats>()?.0)),
            [x, y] => {
                let (Floats(x), Floats(y)) = (x.extract()?, y.extract()?);
                if x.len() != y.len() {
                    return Err(PyValueError::new_err(format!(
                        "x and y must have the same length, got {} and {}",
                        x.len(),
                        y.len()
                    )));
                }
                Ok(HistogramData::Points { x, y })
            }
            _ => Err(PyTypeError::new_err(format!(
                "histogram takes (values) or (x, y), got {} arrays",
                args.len()
            ))),
        }
    }

    /// The number of values or points.
    fn len(&self) -> usize {
        match self {
            HistogramData::Values(values) => values.len(),
            HistogramData::Points { x, .. } => x.len(),
        }
    }
}

/// Check the range given as `name` for `bins`.
fn check_range(name: &str, range: Option<(f64, f64)>, bins: &Bins) -> PyResult<()> {
    let Some((min, max)) = range else {
        return Ok(());
    };
    let Bins::Count { scale, .. } = bins else {
        return Err(PyValueError::new_err(format!(
            "'{name}' only applies to a number of bins; the edges given place them"
        )));
    };
    if !(min.is_finite() && max.is_finite() && min < max) {
        return Err(PyValueError::new_err(format!(
            "{name} must be finite with min < max, got ({min}, {max})"
        )));
    }
    if !scale.is_valid(min) {
        return Err(PyValueError::new_err(format!(
            "{name} must be positive for bins on a log scale, got ({min}, {max})"
        )));
    }
    Ok(())
}

fn bin_scale_error() -> PyErr {
    PyValueError::new_err(
        "'bin_scale' only applies to a number of bins; the edges given place them",
    )
}

/// Reject the keyword arguments given that only apply to `kind`.
fn reject_given(kind: &str, given: &[(&str, bool)]) -> PyResult<()> {
    match given.iter().find(|(_, given)| *given) {
        Some((name, _)) => Err(PyValueError::new_err(format!(
            "'{name}' only applies to {kind}"
        ))),
        None => Ok(()),
    }
}

/// A plotting area in a figure.
#[pyclass(name = "Axes", module = "sakz")]
pub struct PyAxes {
    pub(super) figure: Py<PyFigure>,
    pub(super) generation: u64,
    pub(super) index: usize,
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
        let color = args.color.map(|c| colors_for("color", c, n)).transpose()?;
        let edgecolor = args.edgecolor.map(|c| c.to_color()).transpose()?;
        check_not_negative("linewidth", args.linewidth)?;
        check_alpha(args.alpha)?;

        self.with(py, |axes| {
            let bar = match orientation {
                BarOrientation::Vertical => {
                    let x = positions.on(axes.axis(AxisName::X));
                    axes.bar(x, values)
                }
                BarOrientation::Horizontal => {
                    let y = positions.on(axes.axis(AxisName::Y));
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

/// Values on a grid, given as `(values)` or `(x, y, values)`, with their
/// shape checked: `values[j][i]` at `(x[i], y[j])`. `x` and `y` default to
/// the indices of the columns and rows. A surface calls the values `z`.
struct GridData {
    x: PositionsArg,
    y: PositionsArg,
    values: Vec<Vec<f64>>,
}

impl GridData {
    /// The grid of `args`, with the values called `name` in errors, or a
    /// TypeError that says `usage` for other counts of arrays.
    fn from_args(args: &[Bound<'_, PyAny>], name: &str, usage: &str) -> PyResult<Self> {
        let data = match args {
            [values] => {
                let values = rows(values)?;
                let indices =
                    |n: usize| PositionsArg::Values(Floats((0..n).map(|i| i as f64).collect()));
                let columns = values.first().map_or(0, Vec::len);
                GridData {
                    x: indices(columns),
                    y: indices(values.len()),
                    values,
                }
            }
            [x, y, values] => GridData {
                x: x.extract()?,
                y: y.extract()?,
                values: rows(values)?,
            },
            _ => {
                return Err(PyTypeError::new_err(format!(
                    "{usage}, got {} arrays",
                    args.len()
                )))
            }
        };
        check_rows(name, &data.values, data.x.len(), data.y.len(), None)?;
        Ok(data)
    }
}

/// The rows of an array of values, as nested lists or a 2D array.
fn rows(arg: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<f64>>> {
    let rows: Vec<Floats> = arg.extract()?;
    Ok(rows.into_iter().map(|row| row.0).collect())
}

/// Check that `rows`, called `name`, has a row for each of `y` rows, each
/// with a value for each of `x`; `layer` says which layer they are of 3D
/// values.
fn check_rows(
    name: &str,
    rows: &[Vec<f64>],
    x: usize,
    y: usize,
    layer: Option<usize>,
) -> PyResult<()> {
    let in_layer = layer.map_or(String::new(), |k| format!(" in layer {k}"));
    if rows.len() != y {
        return Err(PyValueError::new_err(format!(
            "{name} must have a row for each y{in_layer}: {y} rows, got {}",
            rows.len()
        )));
    }
    let in_row = |j: usize| match layer {
        Some(k) => format!("layer {k}, row {j}"),
        None => format!("row {j}"),
    };
    match rows.iter().enumerate().find(|(_, row)| row.len() != x) {
        Some((j, row)) => Err(PyValueError::new_err(format!(
            "each row of {name} must have a value for each x: {x}, got {} in {}",
            row.len(),
            in_row(j)
        ))),
        None => Ok(()),
    }
}

/// The data of `heatmap`: `(values)` or `(x, y, values)` for a heatmap, and
/// `(x, y, z, values)` for a 3D one, with their shapes checked.
enum HeatmapData {
    Flat(GridData),
    Space {
        x: PositionsArg,
        y: PositionsArg,
        z: PositionsArg,
        values: Vec<Vec<Vec<f64>>>,
    },
}

impl HeatmapData {
    fn from_args(args: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        let [x, y, z, values] = args.as_slice() else {
            return GridData::from_args(
                &args,
                "values",
                "heatmap takes (values), (x, y, values) or (x, y, z, values)",
            )
            .map(HeatmapData::Flat);
        };
        let (x, y, z): (PositionsArg, PositionsArg, PositionsArg) =
            (x.extract()?, y.extract()?, z.extract()?);
        let values = layers(values, "values", [x.len(), y.len(), z.len()])?;
        Ok(HeatmapData::Space { x, y, z, values })
    }
}

/// The layers of an array of values, called `name`, as nested lists or a 3D
/// array, checked to have a layer for each of `z` points, each a row for
/// each of `y`, and each row a value for each of `x`.
fn layers(
    arg: &Bound<'_, PyAny>,
    name: &str,
    [x, y, z]: [usize; 3],
) -> PyResult<Vec<Vec<Vec<f64>>>> {
    let layers: Vec<Vec<Floats>> = arg.extract()?;
    let layers: Vec<Vec<Vec<f64>>> = layers
        .into_iter()
        .map(|layer| layer.into_iter().map(|row| row.0).collect())
        .collect();
    if layers.len() != z {
        return Err(PyValueError::new_err(format!(
            "{name} must have a layer for each z: {z} layers, got {}",
            layers.len()
        )));
    }
    layers
        .iter()
        .enumerate()
        .try_for_each(|(k, layer)| check_rows(name, layer, x, y, Some(k)))?;
    Ok(layers)
}

/// The numbers of `arg`, called `name`, as an array of any shape up to 3D,
/// flattened.
fn flat_floats(arg: &Bound<'_, PyAny>, name: &str) -> PyResult<Vec<f64>> {
    if let Ok(Floats(values)) = arg.extract() {
        return Ok(values);
    }
    if let Ok(rows) = arg.extract::<Vec<Floats>>() {
        return Ok(rows.into_iter().flat_map(|row| row.0).collect());
    }
    if let Ok(layers) = arg.extract::<Vec<Vec<Floats>>>() {
        return Ok(layers.into_iter().flatten().flat_map(|row| row.0).collect());
    }
    Err(PyTypeError::new_err(format!(
        "{name} must be an array of numbers"
    )))
}

/// The data of `quiver`: `(x, y, u, v)`, or `(x, y, z, u, v, w)` for a 3D
/// quiver plot, each an array of any shape, flattened.
enum QuiverData {
    Flat([Vec<f64>; 4]),
    Space([Vec<f64>; 6]),
}

impl QuiverData {
    fn from_args(args: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        let names: &[&str] = match args.len() {
            4 => &["x", "y", "u", "v"],
            6 => &["x", "y", "z", "u", "v", "w"],
            count => {
                return Err(PyTypeError::new_err(format!(
                    "quiver takes (x, y, u, v) or (x, y, z, u, v, w), got {count} arrays"
                )))
            }
        };
        let arrays = args
            .iter()
            .zip(names)
            .map(|(arg, name)| flat_floats(arg, name))
            .collect::<PyResult<Vec<_>>>()?;
        let count = arrays[0].len();
        for (array, name) in arrays.iter().zip(names) {
            if array.len() != count {
                return Err(PyValueError::new_err(format!(
                    "x and {name} must have the same number of values, got {count} and {}",
                    array.len()
                )));
            }
        }
        Ok(match <[Vec<f64>; 4]>::try_from(arrays) {
            Ok(flat) => QuiverData::Flat(flat),
            Err(arrays) => {
                QuiverData::Space(arrays.try_into().expect("quiver data has 4 or 6 arrays"))
            }
        })
    }

    fn len(&self) -> usize {
        match self {
            QuiverData::Flat(arrays) => arrays[0].len(),
            QuiverData::Space(arrays) => arrays[0].len(),
        }
    }
}

/// The data of `streamplot`: `(x, y, u, v)`, with `u` and `v` given as rows,
/// or `(x, y, z, u, v, w)` for a 3D stream plot, with the components given
/// as layers.
enum StreamplotData {
    Flat {
        x: Vec<f64>,
        y: Vec<f64>,
        u: Vec<Vec<f64>>,
        v: Vec<Vec<f64>>,
    },
    Space {
        x: Vec<f64>,
        y: Vec<f64>,
        z: Vec<f64>,
        u: Vec<Vec<Vec<f64>>>,
        v: Vec<Vec<Vec<f64>>>,
        w: Vec<Vec<Vec<f64>>>,
    },
}

impl StreamplotData {
    fn from_args(args: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        let axis = |arg: &Bound<'_, PyAny>| arg.extract::<Floats>().map(|Floats(v)| v);
        match args.as_slice() {
            [x, y, u, v] => {
                let (x, y) = (axis(x)?, axis(y)?);
                let (u, v) = (rows(u)?, rows(v)?);
                check_rows("u", &u, x.len(), y.len(), None)?;
                check_rows("v", &v, x.len(), y.len(), None)?;
                Ok(StreamplotData::Flat { x, y, u, v })
            }
            [x, y, z, u, v, w] => {
                let (x, y, z) = (axis(x)?, axis(y)?, axis(z)?);
                let shape = [x.len(), y.len(), z.len()];
                Ok(StreamplotData::Space {
                    u: layers(u, "u", shape)?,
                    v: layers(v, "v", shape)?,
                    w: layers(w, "w", shape)?,
                    x,
                    y,
                    z,
                })
            }
            _ => Err(PyTypeError::new_err(format!(
                "streamplot takes (x, y, u, v) or (x, y, z, u, v, w), got {} arrays",
                args.len()
            ))),
        }
    }
}

/// The keyword arguments plots of vector fields share, checked.
struct FieldLook {
    color: Option<Color>,
    colormap: Option<Colormap>,
    color_scale: Option<Scale>,
    color_range: Option<Limits>,
    linewidth: Option<f64>,
    headsize: Option<f64>,
    alpha: Option<f64>,
    label: Option<String>,
    zorder: Option<f64>,
}

impl FieldLook {
    #[allow(clippy::too_many_arguments)]
    fn new(
        color: Option<ColorArg>,
        has_values: bool,
        colormap: Option<&str>,
        color_scale: Option<&str>,
        color_range: Option<Limits>,
        linewidth: Option<f64>,
        headsize: Option<f64>,
        alpha: Option<f64>,
        label: Option<TextArg>,
        zorder: Option<f64>,
    ) -> PyResult<Self> {
        if color.is_some() && (colormap.is_some() || has_values) {
            return Err(PyValueError::new_err(
                "give 'color', or 'values' and 'colormap', not both",
            ));
        }
        check_not_negative("linewidth", linewidth)?;
        check_not_negative("headsize", headsize)?;
        check_alpha(alpha)?;
        Ok(Self {
            color: color.map(|c| c.to_color()).transpose()?,
            colormap: colormap.map(Colormap::named).transpose()?,
            color_scale: color_scale.map(parse::<Scale>).transpose()?,
            color_range,
            linewidth,
            headsize,
            alpha,
            label: label.map(|l| l.0),
            zorder,
        })
    }
}

/// Apply a [`FieldLook`] to `$artist`, a `$kind`, with the setters plots of
/// vector fields share.
macro_rules! apply_field_look {
    ($artist:expr, $kind:ty, $look:expr) => {{
        let (artist, look) = ($artist, $look);
        apply(artist, look.color, <$kind>::color);
        apply(artist, look.colormap, <$kind>::colormap);
        apply(artist, look.color_scale, <$kind>::color_scale);
        apply(artist, look.color_range, |a, (min, max)| {
            a.color_range(min, max)
        });
        apply(artist, look.linewidth, <$kind>::linewidth);
        apply(artist, look.headsize, <$kind>::headsize);
        apply(artist, look.alpha, <$kind>::alpha);
        apply(artist, look.label, <$kind>::label);
        apply(artist, look.zorder, <$kind>::zorder);
    }};
}

/// The `levels` of `contour`: a number of levels, or the levels.
#[derive(FromPyObject)]
enum LevelsArg {
    Count(i64),
    Values(Floats),
}

impl LevelsArg {
    fn to_levels(&self) -> PyResult<Levels> {
        match self {
            LevelsArg::Count(count) => match usize::try_from(*count) {
                Ok(count) if count > 0 => Ok(Levels::Count(count)),
                _ => Err(PyValueError::new_err(format!(
                    "levels must be at least 1, got {count}"
                ))),
            },
            LevelsArg::Values(values) => {
                let values = &values.0;
                if values.is_empty() {
                    return Err(PyValueError::new_err("levels must have at least 1 level"));
                }
                if !values.iter().all(|v| v.is_finite()) || !values.windows(2).all(|w| w[0] < w[1])
                {
                    return Err(PyValueError::new_err(format!(
                        "levels must be finite and increase, got {values:?}"
                    )));
                }
                Ok(Levels::Values(values.clone()))
            }
        }
    }
}

/// The keyword arguments `contour` and `contour3d` share, checked.
struct ContourLook {
    levels: Option<Levels>,
    color: Option<Color>,
    colormap: Option<Colormap>,
    linewidth: Option<f64>,
    linestyle: Option<Dash>,
    alpha: Option<f64>,
}

impl ContourLook {
    fn new(
        levels: Option<LevelsArg>,
        color: Option<ColorArg>,
        colormap: Option<&str>,
        linewidth: Option<f64>,
        linestyle: Option<&str>,
        alpha: Option<f64>,
    ) -> PyResult<Self> {
        if color.is_some() && colormap.is_some() {
            return Err(PyValueError::new_err(
                "give 'color' or 'colormap', not both",
            ));
        }
        check_not_negative("linewidth", linewidth)?;
        check_alpha(alpha)?;
        Ok(Self {
            levels: levels.map(|l| l.to_levels()).transpose()?,
            color: color.map(|c| c.to_color()).transpose()?,
            colormap: colormap.map(Colormap::named).transpose()?,
            linewidth,
            linestyle: linestyle.map(parse::<Dash>).transpose()?,
            alpha,
        })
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

/// Turn the axes, or keep them still, if `animate` says so.
fn set_turning(axes: &mut Axes, animate: Option<bool>) {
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

/// The points of a plot, given positionally: `x`, `y` and, in 3D, `z`.
struct Data {
    pub(super) x: Vec<f64>,
    y: Vec<f64>,
    z: Option<Vec<f64>>,
}

impl Data {
    /// The data of `line`: `(y)`, `(x, y)` or `(x, y, z)`. `x` defaults to
    /// the indices of `y`.
    fn from_line_args(args: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        if args.iter().any(|a| a.is_instance_of::<PyString>()) {
            return Err(PyTypeError::new_err(
                "line takes only data as positional arguments; give a format string as format=...",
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
                    "line takes (y), (x, y) or (x, y, z), got {} arrays; \
                     call line once for each line",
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
    /// Positional arguments are the data, and keyword arguments how it is
    /// drawn. `color` is one color or a color for each point; `values` is a
    /// number for each point, colored through `colormap` on `color_scale`
    /// within `color_range`.
    ///
    /// `rasterize` draws the markers as an image in SVG and PDF output too:
    /// much smaller and faster for many points, but pixels when zoomed in.
    ///
    /// `animate` turns the rotation of 3D axes in SVG output on or off.
    /// It applies to the whole axes, as everything in them turns together;
    /// `set_rotation` sets its speed.
    #[pyo3(signature = (
        x, y, z=None, /, *, size=None, color=None, values=None, marker=None, colormap=None,
        color_scale=None, color_range=None, alpha=None, linewidths=None, edgecolors=None,
        label=None, zorder=None, rasterize=false, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn scatter(
        &self,
        py: Python<'_>,
        x: Floats,
        y: Floats,
        z: Option<Floats>,
        size: Option<NumberArg>,
        color: Option<ColorsArg>,
        values: Option<Floats>,
        marker: Option<&str>,
        colormap: Option<&str>,
        color_scale: Option<&str>,
        color_range: Option<Limits>,
        alpha: Option<f64>,
        linewidths: Option<f64>,
        edgecolors: Option<&Bound<'_, PyAny>>,
        label: Option<TextArg>,
        zorder: Option<f64>,
        rasterize: bool,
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
        if color.is_some() && values.is_some() {
            return Err(PyValueError::new_err("give 'color' or 'values', not both"));
        }
        let colors = color.map(|c| colors_for("color", c, n)).transpose()?;
        if let Some(Floats(values)) = &values {
            if values.len() != n {
                return Err(PyValueError::new_err(format!(
                    "'values' must have a number for each of the {n} points, got {}",
                    values.len()
                )));
            }
        }
        if let Some(NumberArg::Many(Floats(sizes))) = &size {
            check_len("size", sizes.len(), n)?;
        }
        check_alpha(alpha)?;
        if linewidths.is_some_and(|w| w < 0.0) {
            return Err(PyValueError::new_err("linewidths must not be negative"));
        }
        let marker = marker.map(parse::<Marker>).transpose()?;
        let colormap = colormap.map(Colormap::named).transpose()?;
        let color_scale = color_scale.map(parse::<Scale>).transpose()?;
        let edge = edgecolors.map(|e| edge_arg(e, n)).transpose()?;

        self.with(py, |axes| {
            set_turning(axes, animate);
            let scatter = match data.z {
                Some(z) => axes.scatter3d(data.x, data.y, z),
                None => axes.scatter(data.x, data.y),
            };
            match size {
                Some(NumberArg::One(size)) => {
                    scatter.size(size);
                }
                Some(NumberArg::Many(Floats(sizes))) => {
                    scatter.sizes(sizes);
                }
                None => {}
            }
            apply(scatter, colors, |s, c| s.colors(c));
            apply(scatter, values.map(|v| v.0), Scatter::values);
            apply(scatter, marker, Scatter::marker);
            apply(scatter, colormap, Scatter::colormap);
            apply(scatter, color_scale, Scatter::color_scale);
            apply(scatter, color_range, |s, (min, max)| {
                s.color_range(min, max)
            });
            apply(scatter, alpha, Scatter::alpha);
            apply(scatter, linewidths, Scatter::linewidth);
            apply(scatter, edge, Scatter::edgecolor);
            apply(scatter, label.map(|l| l.0), Scatter::label);
            apply(scatter, zorder, Scatter::zorder);
            scatter.rasterize(rasterize);
            Ok(PyScatter {
                at: self.last_artist(py, axes),
            })
        })
    }

    /// A line through the points `(y)`, `(x, y)` or `(x, y, z)` in 3D, where
    /// `x` defaults to the indices of `y`.
    ///
    /// Positional arguments are the data, and keyword arguments, named as
    /// matplotlib's, how it is drawn. `format` is a matplotlib format string
    /// such as `"r--o"`, which the other keyword arguments override.
    /// `animate` is as for `scatter`.
    #[pyo3(signature = (
        *args, format=None, color=None, linestyle=None, linewidth=None, marker=None,
        markersize=None, markerfacecolor=None, markeredgecolor=None,
        markeredgewidth=None, alpha=None, label=None, zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn line(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        format: Option<&str>,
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
    ) -> PyResult<PyLine> {
        self.add_line(
            py,
            args,
            None,
            format,
            color,
            linestyle,
            linewidth,
            marker,
            markersize,
            markerfacecolor,
            markeredgecolor,
            markeredgewidth,
            alpha,
            label,
            zorder,
            animate,
        )
    }

    /// A step plot through the points `(y)`, `(x, y)` or `(x, y, z)` in 3D,
    /// changing value at `where`: `"pre"`, `"post"` or `"mid"`, as
    /// matplotlib's `step`. In 3D, z steps along the path through `(x, y)`.
    /// The other arguments are as for `line`.
    #[pyo3(signature = (
        *args, r#where="pre", format=None, color=None, linestyle=None, linewidth=None,
        marker=None, markersize=None, markerfacecolor=None, markeredgecolor=None,
        markeredgewidth=None, alpha=None, label=None, zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn step(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        r#where: &str,
        format: Option<&str>,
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
    ) -> PyResult<PyLine> {
        let steps = parse::<Steps>(r#where)?;
        self.add_line(
            py,
            args,
            Some(steps),
            format,
            color,
            linestyle,
            linewidth,
            marker,
            markersize,
            markerfacecolor,
            markeredgecolor,
            markeredgewidth,
            alpha,
            label,
            zorder,
            animate,
        )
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
    /// `bottom` where they start on z. `color` colors every bar, and
    /// `colormap` colors each by its height, on `color_scale` within
    /// `color_range`.
    /// `shade` darkens the sides. `animate` is as for `scatter`.
    #[pyo3(signature = (
        x, y, z, /, *, width=0.8, depth=0.8, bottom=0.0, color=None, colormap=None,
        color_scale=None, color_range=None, shade=true, edgecolor=None, linewidth=None, alpha=None,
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
        colormap: Option<&str>,
        color_scale: Option<&str>,
        color_range: Option<Limits>,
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
        if color.is_some() && colormap.is_some() {
            return Err(PyValueError::new_err(
                "give 'color' or 'colormap', not both",
            ));
        }
        check_not_negative("width", Some(width))?;
        check_not_negative("depth", Some(depth))?;
        check_not_negative("linewidth", linewidth)?;
        check_alpha(alpha)?;
        let color = color.map(|c| c.to_color()).transpose()?;
        let colormap = colormap.map(Colormap::named).transpose()?;
        let color_scale = color_scale.map(parse::<Scale>).transpose()?;
        let edgecolor = edgecolor.map(|c| c.to_color()).transpose()?;

        self.with(py, |axes| {
            set_turning(axes, animate);
            let x = x.on(axes.axis(AxisName::X));
            let y = y.on(axes.axis(AxisName::Y));
            let bars = axes.bar3d(x, y, z);
            bars.width(width).depth(depth).bottom(bottom).shade(shade);
            apply(bars, color, Bar3D::color);
            apply(bars, colormap, Bar3D::colormap);
            apply(bars, color_scale, Bar3D::color_scale);
            apply(bars, color_range, |b, (min, max)| b.color_range(min, max));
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

    /// A heatmap: `heatmap(values)` or `heatmap(x, y, values)` colors the
    /// cell at `(x[i], y[j])` by `values[j][i]`, so `values` has a row for
    /// each y; `x` and `y` default to the indices of the columns and rows.
    /// `heatmap(x, y, z, values)` is a 3D heatmap, of boxes colored by
    /// `values[k][j][i]` at `(x[i], y[j], z[k])`. `x`, `y` and `z` are the
    /// centers of the cells: numbers, or names of categories as for `bar`.
    ///
    /// `colormap` colors the cells, on `color_scale` within `color_range`;
    /// cells with NaN are left empty. `edgecolor` and `linewidth` draw
    /// lines around them.
    ///
    /// For a heatmap, `annotate` writes each value in its cell, with
    /// `decimals` decimals in `fontsize` points, and `rasterize` draws the
    /// cells as an image in SVG and PDF output too. For a 3D heatmap, `size`
    /// is how much of its cell each box takes, `shade` darkens their sides,
    /// and `animate` is as for `scatter`.
    #[pyo3(signature = (
        *args, colormap=None, color_scale=None, color_range=None, edgecolor=None,
        linewidth=None, alpha=None, annotate=None, decimals=None, fontsize=None, rasterize=None,
        size=None, shade=None, zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn heatmap(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        colormap: Option<&str>,
        color_scale: Option<&str>,
        color_range: Option<Limits>,
        edgecolor: Option<ColorArg>,
        linewidth: Option<f64>,
        alpha: Option<f64>,
        annotate: Option<bool>,
        decimals: Option<usize>,
        fontsize: Option<f64>,
        rasterize: Option<bool>,
        size: Option<f64>,
        shade: Option<bool>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<Py<PyAny>> {
        let data = HeatmapData::from_args(args)?;
        match &data {
            HeatmapData::Flat(_) => reject_given(
                "3D heatmaps; give x, y, z and values",
                &[
                    ("size", size.is_some()),
                    ("shade", shade.is_some()),
                    ("animate", animate.is_some()),
                ],
            )?,
            HeatmapData::Space { .. } => reject_given(
                "2D heatmaps",
                &[
                    ("annotate", annotate.is_some()),
                    ("decimals", decimals.is_some()),
                    ("fontsize", fontsize.is_some()),
                    ("rasterize", rasterize.is_some()),
                ],
            )?,
        }
        if annotate != Some(true) {
            reject_given(
                "values written in cells; give annotate=True",
                &[
                    ("decimals", decimals.is_some()),
                    ("fontsize", fontsize.is_some()),
                ],
            )?;
        }
        if size.is_some_and(|s| !(0.0..=1.0).contains(&s)) {
            return Err(PyValueError::new_err(format!(
                "size must be within 0..1, got {}",
                size.unwrap_or_default()
            )));
        }
        check_not_negative("linewidth", linewidth)?;
        check_not_negative("fontsize", fontsize)?;
        check_alpha(alpha)?;
        let colormap = colormap.map(Colormap::named).transpose()?;
        let color_scale = color_scale.map(parse::<Scale>).transpose()?;
        let edgecolor = edgecolor.map(|c| c.to_color()).transpose()?;

        self.with(py, |axes| match data {
            HeatmapData::Flat(GridData { x, y, values }) => {
                let x = x.on(axes.axis(AxisName::X));
                let y = y.on(axes.axis(AxisName::Y));
                let heatmap = axes.heatmap(x, y, values);
                apply(heatmap, colormap, Heatmap::colormap);
                apply(heatmap, color_scale, Heatmap::color_scale);
                apply(heatmap, color_range, |h, (min, max)| {
                    h.color_range(min, max)
                });
                apply(heatmap, edgecolor, Heatmap::edgecolor);
                apply(heatmap, linewidth, Heatmap::linewidth);
                apply(heatmap, alpha, Heatmap::alpha);
                apply(heatmap, annotate, Heatmap::annotate);
                apply(heatmap, decimals, Heatmap::decimals);
                apply(heatmap, fontsize, Heatmap::fontsize);
                apply(heatmap, rasterize, Heatmap::rasterize);
                apply(heatmap, zorder, Heatmap::zorder);
                let handle = PyHeatmap {
                    at: self.last_artist(py, axes),
                };
                Ok(Bound::new(py, handle)?.into_any().unbind())
            }
            HeatmapData::Space { x, y, z, values } => {
                set_turning(axes, animate);
                let x = x.on(axes.axis(AxisName::X));
                let y = y.on(axes.axis(AxisName::Y));
                let z = z.on(axes.axis(AxisName::Z));
                let heatmap = axes.heatmap3d(x, y, z, values);
                apply(heatmap, size, Heatmap3D::size);
                apply(heatmap, colormap, Heatmap3D::colormap);
                apply(heatmap, color_scale, Heatmap3D::color_scale);
                apply(heatmap, color_range, |h, (min, max)| {
                    h.color_range(min, max)
                });
                apply(heatmap, shade, Heatmap3D::shade);
                apply(heatmap, edgecolor, Heatmap3D::edgecolor);
                apply(heatmap, linewidth, Heatmap3D::linewidth);
                apply(heatmap, alpha, Heatmap3D::alpha);
                apply(heatmap, zorder, Heatmap3D::zorder);
                let handle = PyHeatmap3D {
                    at: self.last_artist(py, axes),
                };
                Ok(Bound::new(py, handle)?.into_any().unbind())
            }
        })
    }

    /// A contour plot: `contour(values)` or `contour(x, y, values)` draws
    /// lines where `values[j][i]`, at `(x[i], y[j])`, crosses each level, so
    /// `values` has a row for each y; `x` and `y` default to the indices of
    /// the columns and rows.
    ///
    /// `levels` is the levels, or a number: up to about that many levels at
    /// round values. `style` is "lines", or "filled" for bands of color
    /// between consecutive levels. `color` colors every level, and
    /// `colormap` each by its value within `color_range`. `linewidth` and
    /// `linestyle` are those of the lines. Values that are NaN leave a hole.
    #[pyo3(signature = (
        *args, levels=None, style=None, color=None, colormap=None, color_range=None,
        linewidth=None, linestyle=None, alpha=None, zorder=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn contour(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        levels: Option<LevelsArg>,
        style: Option<&str>,
        color: Option<ColorArg>,
        colormap: Option<&str>,
        color_range: Option<Limits>,
        linewidth: Option<f64>,
        linestyle: Option<&str>,
        alpha: Option<f64>,
        zorder: Option<f64>,
    ) -> PyResult<PyContour> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        let data =
            GridData::from_args(&args, "values", "contour takes (values) or (x, y, values)")?;
        let style = style.map(parse::<ContourStyle>).transpose()?;
        let look = ContourLook::new(levels, color, colormap, linewidth, linestyle, alpha)?;
        self.with(py, |axes| {
            let x = data.x.on(axes.axis(AxisName::X));
            let y = data.y.on(axes.axis(AxisName::Y));
            let contour = axes.contour(x, y, data.values);
            apply(contour, style, Contour::style);
            apply(contour, look.levels, Contour::levels);
            apply(contour, look.color, Contour::color);
            apply(contour, look.colormap, Contour::colormap);
            apply(contour, color_range, |c, (min, max)| {
                c.color_range(min, max)
            });
            apply(contour, look.linewidth, Contour::linewidth);
            apply(contour, look.linestyle, Contour::linestyle);
            apply(contour, look.alpha, Contour::alpha);
            apply(contour, zorder, Contour::zorder);
            Ok(PyContour {
                at: self.last_artist(py, axes),
            })
        })
    }

    /// A 3D contour plot: the lines of `contour`, each lifted to its level
    /// on z. It takes the arguments of `contour` but `style`, and
    /// `animate`, as for `scatter`. Over a `surface` of the same values, the
    /// lines lie on it, and the surface hides those behind it.
    #[pyo3(signature = (
        *args, levels=None, color=None, colormap=None, color_range=None, linewidth=None,
        linestyle=None, alpha=None, zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn contour3d(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        levels: Option<LevelsArg>,
        color: Option<ColorArg>,
        colormap: Option<&str>,
        color_range: Option<Limits>,
        linewidth: Option<f64>,
        linestyle: Option<&str>,
        alpha: Option<f64>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<PyContour3D> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        let data = GridData::from_args(
            &args,
            "values",
            "contour3d takes (values) or (x, y, values)",
        )?;
        let look = ContourLook::new(levels, color, colormap, linewidth, linestyle, alpha)?;
        self.with(py, |axes| {
            set_turning(axes, animate);
            let x = data.x.on(axes.axis(AxisName::X));
            let y = data.y.on(axes.axis(AxisName::Y));
            let contour = axes.contour3d(x, y, data.values);
            apply(contour, look.levels, Contour3D::levels);
            apply(contour, look.color, Contour3D::color);
            apply(contour, look.colormap, Contour3D::colormap);
            apply(contour, color_range, |c, (min, max)| {
                c.color_range(min, max)
            });
            apply(contour, look.linewidth, Contour3D::linewidth);
            apply(contour, look.linestyle, Contour3D::linestyle);
            apply(contour, look.alpha, Contour3D::alpha);
            apply(contour, zorder, Contour3D::zorder);
            Ok(PyContour3D {
                at: self.last_artist(py, axes),
            })
        })
    }

    /// A surface: `surface(z)` or `surface(x, y, z)` draws a face between
    /// each four neighboring points of the heights `z[j][i]` at
    /// `(x[i], y[j])`, so `z` has a row for each y; `x` and `y` default to
    /// the indices of the columns and rows.
    ///
    /// `color` colors every face, and `colormap` each by its height, on
    /// `color_scale` within `color_range`. `shade` darkens faces turned away
    /// from the light; it is on in one color and off through a colormap
    /// unless given. Faces with a corner that is NaN are left out. A `mesh`
    /// over the same grid draws the edges of the faces. `animate` is as for
    /// `scatter`.
    #[pyo3(signature = (
        *args, color=None, colormap=None, color_scale=None, color_range=None, shade=None,
        alpha=None, zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn surface(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        color: Option<ColorArg>,
        colormap: Option<&str>,
        color_scale: Option<&str>,
        color_range: Option<Limits>,
        shade: Option<bool>,
        alpha: Option<f64>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<PySurface> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        let data = GridData::from_args(&args, "z", "surface takes (z) or (x, y, z)")?;
        if color.is_some() && colormap.is_some() {
            return Err(PyValueError::new_err(
                "give 'color' or 'colormap', not both",
            ));
        }
        check_alpha(alpha)?;
        let color = color.map(|c| c.to_color()).transpose()?;
        let colormap = colormap.map(Colormap::named).transpose()?;
        let color_scale = color_scale.map(parse::<Scale>).transpose()?;

        self.with(py, |axes| {
            set_turning(axes, animate);
            let x = data.x.on(axes.axis(AxisName::X));
            let y = data.y.on(axes.axis(AxisName::Y));
            let surface = axes.surface(x, y, data.values);
            apply(surface, color, Surface::color);
            apply(surface, colormap, Surface::colormap);
            apply(surface, color_scale, Surface::color_scale);
            apply(surface, color_range, |s, (min, max)| {
                s.color_range(min, max)
            });
            apply(surface, shade, Surface::shade);
            apply(surface, alpha, Surface::alpha);
            apply(surface, zorder, Surface::zorder);
            Ok(PySurface {
                at: self.last_artist(py, axes),
            })
        })
    }

    /// A mesh: `mesh(z)` or `mesh(x, y, z)` draws lines between neighboring
    /// points of the heights `z[j][i]` at `(x[i], y[j])`, as for `surface`.
    /// Over a surface of the same grid, the lines are the edges of its
    /// faces: surfaces and meshes are drawn together from back to front, so
    /// the surface hides the lines behind it.
    ///
    /// `strides`, a number or one for x and one for y, draws only every so
    /// many lines, as matplotlib's `cstride` and `rstride`, and the last;
    /// each still passes through every point along it, so that a fine
    /// surface keeps its colors under a sparser mesh. `color`, `linewidth`
    /// in points, and `alpha` style the lines. Lines to a point that is NaN
    /// are left out. `animate` is as for `scatter`.
    #[pyo3(signature = (
        *args, strides=None, color=None, linewidth=None, alpha=None, zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn mesh(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        strides: Option<StridesArg>,
        color: Option<ColorArg>,
        linewidth: Option<f64>,
        alpha: Option<f64>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<PyMesh> {
        let args: Vec<Bound<'_, PyAny>> = args.iter().collect();
        let data = GridData::from_args(&args, "z", "mesh takes (z) or (x, y, z)")?;
        let strides = strides.map(|s| s.to_strides()).transpose()?;
        check_not_negative("linewidth", linewidth)?;
        check_alpha(alpha)?;
        let color = color.map(|c| c.to_color()).transpose()?;

        self.with(py, |axes| {
            set_turning(axes, animate);
            let x = data.x.on(axes.axis(AxisName::X));
            let y = data.y.on(axes.axis(AxisName::Y));
            let mesh = axes.mesh(x, y, data.values);
            if let Some((x, y)) = strides {
                mesh.strides(x, y);
            }
            apply(mesh, color, Mesh::color);
            apply(mesh, linewidth, Mesh::linewidth);
            apply(mesh, alpha, Mesh::alpha);
            apply(mesh, zorder, Mesh::zorder);
            Ok(PyMesh {
                at: self.last_artist(py, axes),
            })
        })
    }

    /// A box plot: `boxplot(data)` or `boxplot(positions, data)` draws a box
    /// for each set of values in `data`, at `positions`: numbers, or names
    /// of categories as for `bar`, which default to 0, 1, 2, ... `data` is
    /// a sequence of sets, each a sequence or array of values, or one set
    /// alone; a 2D array gives a box for each row. `boxplot(x, y, data)` is
    /// a 3D box plot, of a box for the set `data[j][i]` at `(x[i], y[j])`.
    ///
    /// Each box runs from the first to the third quartile, with a line at
    /// the median. `whiskers` is how far they reach: the farthest values
    /// within a number of interquartile ranges of the box, 1.5 unless
    /// given, "extremes", or `(low, high)` percentiles. `outliers` draws the
    /// values past them. `color` fills the boxes, and `edgecolor`, black
    /// unless given, colors the lines `linewidth` points wide. Values that
    /// are not finite are left out.
    ///
    /// `width` is the size of the boxes along the positions, and in 3D
    /// along x, with `depth` along y. `orientation` is "vertical", with the
    /// positions on x, or "horizontal". In 3D, `shade` darkens the sides of
    /// the boxes, and `animate` is as for `scatter`.
    #[pyo3(signature = (
        *args, whiskers=None, outliers=None, width=None, depth=None, orientation=None,
        color=None, edgecolor=None, linewidth=None, shade=None, alpha=None, label=None,
        zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn boxplot(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        whiskers: Option<WhiskersArg>,
        outliers: Option<bool>,
        width: Option<f64>,
        depth: Option<f64>,
        orientation: Option<&str>,
        color: Option<ColorArg>,
        edgecolor: Option<ColorArg>,
        linewidth: Option<f64>,
        shade: Option<bool>,
        alpha: Option<f64>,
        label: Option<TextArg>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<Py<PyAny>> {
        let data = BoxPlotData::from_args(args)?;
        match &data {
            BoxPlotData::Flat { .. } => reject_given(
                "3D box plots; give x, y and data",
                &[
                    ("depth", depth.is_some()),
                    ("shade", shade.is_some()),
                    ("animate", animate.is_some()),
                ],
            )?,
            BoxPlotData::Grid { .. } => reject_given(
                "box plots of positions; in 3D they stand on z",
                &[("orientation", orientation.is_some())],
            )?,
        }
        let whiskers = whiskers.map(|w| w.to_whiskers()).transpose()?;
        let orientation = orientation.map(parse::<BarOrientation>).transpose()?;
        check_not_negative("width", width)?;
        check_not_negative("depth", depth)?;
        check_not_negative("linewidth", linewidth)?;
        check_alpha(alpha)?;
        let color = color.map(|c| c.to_color()).transpose()?;
        let edgecolor = edgecolor.map(|c| c.to_color()).transpose()?;
        let label = label.map(|l| l.0);

        self.with(py, |axes| match data {
            BoxPlotData::Flat {
                positions,
                datasets,
            } => {
                let boxes = match orientation.unwrap_or_default() {
                    BarOrientation::Vertical => {
                        let x = positions.on(axes.axis(AxisName::X));
                        axes.boxplot(x, datasets)
                    }
                    BarOrientation::Horizontal => {
                        let y = positions.on(axes.axis(AxisName::Y));
                        axes.boxploth(y, datasets)
                    }
                };
                apply(boxes, whiskers, BoxPlot::whiskers);
                apply(boxes, outliers, BoxPlot::outliers);
                apply(boxes, width, BoxPlot::width);
                apply(boxes, color, BoxPlot::color);
                apply(boxes, edgecolor, BoxPlot::edgecolor);
                apply(boxes, linewidth, BoxPlot::linewidth);
                apply(boxes, alpha, BoxPlot::alpha);
                apply(boxes, label, BoxPlot::label);
                apply(boxes, zorder, BoxPlot::zorder);
                let handle = PyBoxPlot {
                    at: self.last_artist(py, axes),
                };
                Ok(Bound::new(py, handle)?.into_any().unbind())
            }
            BoxPlotData::Grid { x, y, datasets } => {
                set_turning(axes, animate);
                let x = x.on(axes.axis(AxisName::X));
                let y = y.on(axes.axis(AxisName::Y));
                let boxes = axes.boxplot3d(x, y, datasets);
                apply(boxes, whiskers, BoxPlot3D::whiskers);
                apply(boxes, outliers, BoxPlot3D::outliers);
                apply(boxes, width, BoxPlot3D::width);
                apply(boxes, depth, BoxPlot3D::depth);
                apply(boxes, color, BoxPlot3D::color);
                apply(boxes, edgecolor, BoxPlot3D::edgecolor);
                apply(boxes, linewidth, BoxPlot3D::linewidth);
                apply(boxes, shade, BoxPlot3D::shade);
                apply(boxes, alpha, BoxPlot3D::alpha);
                apply(boxes, label, BoxPlot3D::label);
                apply(boxes, zorder, BoxPlot3D::zorder);
                let handle = PyBoxPlot3D {
                    at: self.last_artist(py, axes),
                };
                Ok(Bound::new(py, handle)?.into_any().unbind())
            }
        })
    }

    /// A histogram of `values`: the values sorted into bins, with a bar for
    /// each bin as high as the number of values in it. Given `x` and `y`
    /// instead, a 3D histogram of the points `(x[k], y[k])`: a 3D bar on
    /// each bin of a grid.
    ///
    /// `bins` is a number of bins of the same width, spaced evenly on
    /// `bin_scale` over `range` or the range of the data, or the edges of the
    /// bins. `weights` are what each value adds to its bin instead of 1.
    /// `statistic` is what the heights show: "count", "fraction" of the
    /// values, or "density", the fraction per unit of width, or of area in
    /// 3D. `cumulative` makes each bin hold all the values up to its upper
    /// edge. `orientation` is "vertical", with bins on x, or "horizontal",
    /// and `style` is "bars", "filled" or "step", an outline alone.
    ///
    /// In 3D, `bins` sets the bins along both x and y, and `x_bins` and
    /// `y_bins` each along one; `x_range` and `y_range` are the ranges they
    /// cover. `size` is how much of its bin each bar takes, and `colormap`,
    /// `color_scale`, `color_range`, `shade` and `animate` are as for
    /// `bar3d`.
    #[pyo3(signature = (
        *args, bins=None, x_bins=None, y_bins=None, bin_scale=None, range=None, x_range=None,
        y_range=None, weights=None, statistic=None, cumulative=None, orientation=None,
        style=None, bottom=None, size=None, color=None, colormap=None, color_scale=None,
        color_range=None, shade=None, edgecolor=None, linewidth=None, alpha=None, label=None,
        zorder=None, animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn histogram(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        bins: Option<BinsArg>,
        x_bins: Option<BinsArg>,
        y_bins: Option<BinsArg>,
        bin_scale: Option<&str>,
        range: Option<(f64, f64)>,
        x_range: Option<(f64, f64)>,
        y_range: Option<(f64, f64)>,
        weights: Option<Floats>,
        statistic: Option<&str>,
        cumulative: Option<bool>,
        orientation: Option<&str>,
        style: Option<&str>,
        bottom: Option<f64>,
        size: Option<f64>,
        color: Option<ColorArg>,
        colormap: Option<&str>,
        color_scale: Option<&str>,
        color_range: Option<Limits>,
        shade: Option<bool>,
        edgecolor: Option<ColorArg>,
        linewidth: Option<f64>,
        alpha: Option<f64>,
        label: Option<TextArg>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<Py<PyAny>> {
        let data = HistogramData::from_args(args)?;
        match &data {
            HistogramData::Values(_) => reject_given(
                "3D histograms; give x and y",
                &[
                    ("x_bins", x_bins.is_some()),
                    ("y_bins", y_bins.is_some()),
                    ("x_range", x_range.is_some()),
                    ("y_range", y_range.is_some()),
                    ("size", size.is_some()),
                    ("colormap", colormap.is_some()),
                    ("color_scale", color_scale.is_some()),
                    ("color_range", color_range.is_some()),
                    ("shade", shade.is_some()),
                    ("animate", animate.is_some()),
                ],
            )?,
            HistogramData::Points { .. } => {
                if range.is_some() {
                    return Err(PyValueError::new_err(
                        "'range' only applies to histograms of values; give x_range and y_range",
                    ));
                }
                reject_given(
                    "histograms of values, not of x and y",
                    &[
                        ("cumulative", cumulative.is_some()),
                        ("orientation", orientation.is_some()),
                        ("style", style.is_some()),
                        ("bottom", bottom.is_some()),
                    ],
                )?;
                if bins.is_some() && (x_bins.is_some() || y_bins.is_some()) {
                    return Err(PyValueError::new_err(
                        "'bins' sets the bins along both x and y; give it, or x_bins and y_bins",
                    ));
                }
            }
        }
        let bin_scale = bin_scale.map(parse::<Scale>).transpose()?;
        let bins_of = |name: &str, bins: Option<BinsArg>| {
            bins.unwrap_or(BinsArg::Count(10)).to_bins(name, bin_scale)
        };
        let n = data.len();
        if let Some(Floats(weights)) = &weights {
            if weights.len() != n {
                return Err(PyValueError::new_err(format!(
                    "weights must have one weight for each value, {n}, got {}",
                    weights.len()
                )));
            }
        }
        let statistic = statistic.map(parse::<Statistic>).transpose()?;
        let style = style.map(parse::<HistogramStyle>).transpose()?;
        if style == Some(HistogramStyle::Step) && edgecolor.is_some() {
            return Err(PyValueError::new_err(
                "'edgecolor' only applies to the styles 'bars' and 'filled'; \
                 a step is drawn in 'color'",
            ));
        }
        if size.is_some_and(|s| !(0.0..=1.0).contains(&s)) {
            return Err(PyValueError::new_err(format!(
                "size must be within 0..1, got {}",
                size.unwrap_or_default()
            )));
        }
        let orientation = orientation.map(parse::<BarOrientation>).transpose()?;
        let colormap = colormap.map(Colormap::named).transpose()?;
        let color_scale = color_scale.map(parse::<Scale>).transpose()?;
        let color = color.map(|c| c.to_color()).transpose()?;
        let edgecolor = edgecolor.map(|c| c.to_color()).transpose()?;
        check_not_negative("linewidth", linewidth)?;
        check_alpha(alpha)?;
        let weights = weights.map(|w| w.0);
        let label = label.map(|l| l.0);

        match data {
            HistogramData::Values(values) => {
                let bins = bins_of("bins", bins)?;
                check_range("range", range, &bins)?;
                if bin_scale.is_some() && matches!(bins, Bins::Edges(_)) {
                    return Err(bin_scale_error());
                }
                self.with(py, |axes| {
                    let histogram = axes.histogram(values);
                    apply(histogram, range, |h, (min, max)| h.range(min, max));
                    apply(histogram, weights, Histogram::weights);
                    histogram.bins(bins);
                    apply(histogram, statistic, Histogram::statistic);
                    apply(histogram, cumulative, Histogram::cumulative);
                    apply(histogram, orientation, Histogram::orientation);
                    apply(histogram, style, Histogram::style);
                    apply(histogram, bottom, Histogram::bottom);
                    apply(histogram, color, Histogram::color);
                    apply(histogram, edgecolor, Histogram::edgecolor);
                    apply(histogram, linewidth, Histogram::linewidth);
                    apply(histogram, alpha, Histogram::alpha);
                    apply(histogram, label, Histogram::label);
                    apply(histogram, zorder, Histogram::zorder);
                    let handle = PyHistogram {
                        at: self.last_artist(py, axes),
                    };
                    Ok(Bound::new(py, handle)?.into_any().unbind())
                })
            }
            HistogramData::Points { x, y } => {
                let (x_bins, y_bins) = match bins {
                    Some(bins) => {
                        let bins = bins_of("bins", Some(bins))?;
                        (bins.clone(), bins)
                    }
                    None => (bins_of("x_bins", x_bins)?, bins_of("y_bins", y_bins)?),
                };
                check_range("x_range", x_range, &x_bins)?;
                check_range("y_range", y_range, &y_bins)?;
                if bin_scale.is_some()
                    && matches!(x_bins, Bins::Edges(_))
                    && matches!(y_bins, Bins::Edges(_))
                {
                    return Err(bin_scale_error());
                }
                self.with(py, |axes| {
                    set_turning(axes, animate);
                    let histogram = axes.histogram3d(x, y);
                    apply(histogram, x_range, |h, (min, max)| h.x_range(min, max));
                    apply(histogram, y_range, |h, (min, max)| h.y_range(min, max));
                    apply(histogram, weights, Histogram3D::weights);
                    histogram.x_bins(x_bins).y_bins(y_bins);
                    apply(histogram, statistic, Histogram3D::statistic);
                    apply(histogram, size, Histogram3D::size);
                    apply(histogram, color, Histogram3D::color);
                    apply(histogram, colormap, Histogram3D::colormap);
                    apply(histogram, color_scale, Histogram3D::color_scale);
                    apply(histogram, color_range, |h, (min, max)| {
                        h.color_range(min, max)
                    });
                    apply(histogram, shade, Histogram3D::shade);
                    apply(histogram, edgecolor, Histogram3D::edgecolor);
                    apply(histogram, linewidth, Histogram3D::linewidth);
                    apply(histogram, alpha, Histogram3D::alpha);
                    apply(histogram, label, Histogram3D::label);
                    apply(histogram, zorder, Histogram3D::zorder);
                    let handle = PyHistogram3D {
                        at: self.last_artist(py, axes),
                    };
                    Ok(Bound::new(py, handle)?.into_any().unbind())
                })
            }
        }
    }

    /// A quiver plot: `quiver(x, y, u, v)` draws an arrow at each point
    /// `(x, y)` along the vector `(u, v)`, and `quiver(x, y, z, u, v, w)` a
    /// 3D one. The arrays may have any shape, such as the 2D arrays of
    /// `numpy.meshgrid`, and are flattened.
    ///
    /// Arrows are drawn in data units, `length_scale` long per unit of the
    /// vectors; by default, the longest is about as long as the arrows are
    /// apart. `color` colors every arrow, and `colormap` each by its
    /// `values`, one for each arrow, or by its length if none are given, on
    /// `color_scale` within `color_range`. `linewidth` is the width of the
    /// shafts and `headsize` the length of the heads, in points. Arrows with
    /// a value that is not finite are left out. `animate` is as for
    /// `scatter`.
    #[pyo3(signature = (
        *args, length_scale=None, color=None, values=None, colormap=None, color_scale=None,
        color_range=None, linewidth=None, headsize=None, alpha=None, label=None, zorder=None,
        animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn quiver(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        length_scale: Option<f64>,
        color: Option<ColorArg>,
        values: Option<Bound<'_, PyAny>>,
        colormap: Option<&str>,
        color_scale: Option<&str>,
        color_range: Option<Limits>,
        linewidth: Option<f64>,
        headsize: Option<f64>,
        alpha: Option<f64>,
        label: Option<TextArg>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<Py<PyAny>> {
        let data = QuiverData::from_args(args)?;
        if let QuiverData::Flat(_) = data {
            reject_given(
                "3D quiver plots; give x, y, z, u, v and w",
                &[("animate", animate.is_some())],
            )?;
        }
        if length_scale.is_some_and(|s| !(s.is_finite() && s > 0.0)) {
            return Err(PyValueError::new_err(format!(
                "length_scale must be above 0, got {}",
                length_scale.unwrap_or_default()
            )));
        }
        let values = values
            .map(|values| flat_floats(&values, "values"))
            .transpose()?;
        if let Some(values) = &values {
            if values.len() != data.len() {
                return Err(PyValueError::new_err(format!(
                    "values must have a value for each arrow: {}, got {}",
                    data.len(),
                    values.len()
                )));
            }
        }
        let look = FieldLook::new(
            color,
            values.is_some(),
            colormap,
            color_scale,
            color_range,
            linewidth,
            headsize,
            alpha,
            label,
            zorder,
        )?;
        self.with(py, |axes| match data {
            QuiverData::Flat([x, y, u, v]) => {
                let quiver = axes.quiver(x, y, u, v);
                apply(quiver, values, Quiver::values);
                apply(quiver, length_scale, Quiver::length_scale);
                apply_field_look!(quiver, Quiver, look);
                let handle = PyQuiver {
                    at: self.last_artist(py, axes),
                };
                Ok(Bound::new(py, handle)?.into_any().unbind())
            }
            QuiverData::Space([x, y, z, u, v, w]) => {
                set_turning(axes, animate);
                let quiver = axes.quiver3d(x, y, z, u, v, w);
                apply(quiver, values, Quiver3D::values);
                apply(quiver, length_scale, Quiver3D::length_scale);
                apply_field_look!(quiver, Quiver3D, look);
                let handle = PyQuiver3D {
                    at: self.last_artist(py, axes),
                };
                Ok(Bound::new(py, handle)?.into_any().unbind())
            }
        })
    }

    /// A stream plot: `streamplot(x, y, u, v)` draws lines that follow the
    /// vectors `(u[j][i], v[j][i])` at `(x[i], y[j])` on a grid, so `u` and
    /// `v` have a row for each y, spread evenly over it with an arrowhead
    /// halfway along each, as matplotlib does. `streamplot(x, y, z, u, v, w)`
    /// draws a 3D one, with the components given as layers for each z, as
    /// `values` of a 3D `heatmap`.
    ///
    /// `density` spreads the lines more closely, or more thinly below 1.
    /// `color` colors every line, and `colormap` each by `values`, given on
    /// the grid as the components are, or by how long the vectors are if
    /// none are given, on `color_scale` within `color_range`. `linewidth`
    /// is the width of the lines and `headsize` the length of the heads, in
    /// points. Lines stop where the vectors are not finite. `animate` is as
    /// for `scatter`.
    #[pyo3(signature = (
        *args, density=None, color=None, values=None, colormap=None, color_scale=None,
        color_range=None, linewidth=None, headsize=None, alpha=None, label=None, zorder=None,
        animate=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn streamplot(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        density: Option<f64>,
        color: Option<ColorArg>,
        values: Option<Bound<'_, PyAny>>,
        colormap: Option<&str>,
        color_scale: Option<&str>,
        color_range: Option<Limits>,
        linewidth: Option<f64>,
        headsize: Option<f64>,
        alpha: Option<f64>,
        label: Option<TextArg>,
        zorder: Option<f64>,
        animate: Option<bool>,
    ) -> PyResult<Py<PyAny>> {
        let data = StreamplotData::from_args(args)?;
        if let StreamplotData::Flat { .. } = data {
            reject_given(
                "3D stream plots; give x, y, z, u, v and w",
                &[("animate", animate.is_some())],
            )?;
        }
        if density.is_some_and(|d| !(d.is_finite() && d > 0.0)) {
            return Err(PyValueError::new_err(format!(
                "density must be above 0, got {}",
                density.unwrap_or_default()
            )));
        }
        let look = FieldLook::new(
            color,
            values.is_some(),
            colormap,
            color_scale,
            color_range,
            linewidth,
            headsize,
            alpha,
            label,
            zorder,
        )?;
        match data {
            StreamplotData::Flat { x, y, u, v } => {
                let values = values.map(|values| rows(&values)).transpose()?;
                if let Some(values) = &values {
                    check_rows("values", values, x.len(), y.len(), None)?;
                }
                self.with(py, |axes| {
                    let streamplot = axes.streamplot(x, y, u, v);
                    apply(streamplot, values, Streamplot::values);
                    apply(streamplot, density, Streamplot::density);
                    apply_field_look!(streamplot, Streamplot, look);
                    let handle = PyStreamplot {
                        at: self.last_artist(py, axes),
                    };
                    Ok(Bound::new(py, handle)?.into_any().unbind())
                })
            }
            StreamplotData::Space { x, y, z, u, v, w } => {
                let shape = [x.len(), y.len(), z.len()];
                let values = values
                    .map(|values| layers(&values, "values", shape))
                    .transpose()?;
                self.with(py, |axes| {
                    set_turning(axes, animate);
                    let streamplot = axes.streamplot3d(x, y, z, u, v, w);
                    apply(streamplot, values, Streamplot3D::values);
                    apply(streamplot, density, Streamplot3D::density);
                    apply_field_look!(streamplot, Streamplot3D, look);
                    let handle = PyStreamplot3D {
                        at: self.last_artist(py, axes),
                    };
                    Ok(Bound::new(py, handle)?.into_any().unbind())
                })
            }
        }
    }

    /// View limits, as `(min, max)` for each axis given. `None` for a bound
    /// keeps it autoscaled, and `min > max` inverts the axis.
    #[pyo3(signature = (*, x=None, y=None, z=None))]
    fn set_limits(
        &self,
        py: Python<'_>,
        x: Option<Limits>,
        y: Option<Limits>,
        z: Option<Limits>,
    ) -> PyResult<()> {
        let limits = per_axis("set_limits", [x, y, z])?;
        self.with(py, |axes| {
            for (name, (min, max)) in limits {
                axes.axis(name).set_limits(min, max);
            }
            Ok(())
        })
    }

    /// The view limits of `axis`, `'x'`, `'y'` or `'z'`, autoscaled from
    /// the data where not set.
    fn get_limits(&self, py: Python<'_>, axis: &str) -> PyResult<(f64, f64)> {
        let name = parse::<AxisName>(axis)?;
        self.with(py, |axes| Ok(axes.get_limits(name)))
    }

    /// The scale of each axis given, `'linear'` or `'log'`.
    #[pyo3(signature = (*, x=None, y=None, z=None))]
    fn set_scale(
        &self,
        py: Python<'_>,
        x: Option<&str>,
        y: Option<&str>,
        z: Option<&str>,
    ) -> PyResult<()> {
        let scales = per_axis("set_scale", [x, y, z])?
            .into_iter()
            .map(|(name, scale)| Ok((name, parse::<Scale>(scale)?)))
            .collect::<PyResult<Vec<_>>>()?;
        self.with(py, |axes| {
            for (name, scale) in scales {
                axes.axis(name).set_scale(scale);
            }
            Ok(())
        })
    }

    /// The label of each axis given, all in the style given.
    #[pyo3(signature = (
        *, x=None, y=None, z=None, label_padding=None, fontsize=None, color=None, fontweight=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn set_label(
        &self,
        py: Python<'_>,
        x: Option<TextArg>,
        y: Option<TextArg>,
        z: Option<TextArg>,
        label_padding: Option<f64>,
        fontsize: Option<f64>,
        color: Option<ColorArg>,
        fontweight: Option<&str>,
    ) -> PyResult<()> {
        let labels = per_axis("set_label", [x, y, z])?;
        let color = color.map(|c| c.to_color()).transpose()?;
        self.with(py, |axes| {
            for (name, text) in labels {
                let axis = axes.axis(name);
                if let Some(pad) = label_padding {
                    axis.set_label_padding(pad);
                }
                let label = axis.set_label(text.0);
                apply(label, fontsize, Label::fontsize);
                apply(label, color, Label::color);
                apply(
                    label,
                    fontweight.map(parse_fontweight).transpose()?,
                    Label::bold,
                );
            }
            Ok(())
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

    /// Ticks at these positions on each axis given, instead of chosen ones.
    #[pyo3(signature = (*, x=None, y=None, z=None))]
    fn set_ticks(
        &self,
        py: Python<'_>,
        x: Option<Floats>,
        y: Option<Floats>,
        z: Option<Floats>,
    ) -> PyResult<()> {
        let ticks = per_axis("set_ticks", [x, y, z])?;
        self.with(py, |axes| {
            for (name, Floats(values)) in ticks {
                axes.axis(name).set_ticks(values);
            }
            Ok(())
        })
    }

    /// Labels for the ticks set by `set_ticks` on each axis given, in order.
    #[pyo3(signature = (*, x=None, y=None, z=None))]
    fn set_tick_labels(
        &self,
        py: Python<'_>,
        x: Option<Vec<TextArg>>,
        y: Option<Vec<TextArg>>,
        z: Option<Vec<TextArg>>,
    ) -> PyResult<()> {
        let labels = per_axis("set_tick_labels", [x, y, z])?;
        self.with(py, |axes| {
            for (name, labels) in labels {
                axes.axis(name).set_tick_labels(texts(labels));
            }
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
                axes.axis(AxisName::X).grid(visible);
            }
            if y {
                axes.axis(AxisName::Y).grid(visible);
            }
            Ok(())
        })
    }

    /// Show a legend of the labeled scatter plots.
    #[pyo3(signature = (*, location="best", frame=true, title=None, fontsize=None, columns=1))]
    fn legend(
        &self,
        py: Python<'_>,
        location: &str,
        frame: bool,
        title: Option<TextArg>,
        fontsize: Option<f64>,
        columns: usize,
    ) -> PyResult<()> {
        let location = parse::<LegendLocation>(location)?;
        if columns == 0 {
            return Err(PyValueError::new_err("columns must be positive"));
        }
        self.with(py, |axes| {
            let legend = axes.legend();
            legend.location(location).frame(frame).columns(columns);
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
                axes.axis(AxisName::X).set_margin(x);
            }
            if let Some(y) = y {
                axes.axis(AxisName::Y).set_margin(y);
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

    fn set_frame_on(&self, py: Python<'_>, on: bool) -> PyResult<()> {
        self.with(py, |axes| {
            axes.set_frame_on(on);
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
    #[pyo3(signature = (elevation=None, azimuth=None))]
    fn set_view(
        &self,
        py: Python<'_>,
        elevation: Option<f64>,
        azimuth: Option<f64>,
    ) -> PyResult<()> {
        self.with(py, |axes| {
            axes.set_view(elevation.unwrap_or(30.0), azimuth.unwrap_or(-60.0));
            Ok(())
        })
    }

    /// How 3D axes turn in SVG and AVIF output: a turn every `period`
    /// seconds, or still with `None`. Negative periods turn clockwise. AVIF
    /// output shows `frames` frames per turn.
    #[pyo3(signature = (period=12.0, *, frames=120))]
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
    axes.axis(AxisName::X).set_visible(visible);
    axes.axis(AxisName::Y).set_visible(visible);
    axes.axis(AxisName::Z).set_visible(visible);
    axes.set_frame_on(visible);
}

impl PyAxes {
    /// A line through the points in `args`, in steps unless `steps` is `None`.
    #[allow(clippy::too_many_arguments)]
    fn add_line(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        steps: Option<Steps>,
        format: Option<&str>,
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
    ) -> PyResult<PyLine> {
        let data = Data::from_line_args(args)?;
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
        let format = format.map(parse::<LineFormat>).transpose()?;
        let color = color.map(|c| c.to_color()).transpose()?;
        let linestyle = linestyle.map(parse_linestyle).transpose()?;
        let marker = marker.map(parse_marker).transpose()?;
        let markerfacecolor = markerfacecolor.map(|c| c.to_color()).transpose()?;
        let markeredgecolor = markeredgecolor.map(|c| c.to_color()).transpose()?;

        self.with(py, |axes| {
            set_turning(axes, animate);
            let line = match data.z {
                Some(z) => axes.line3d(data.x, data.y, z),
                None => axes.line(data.x, data.y),
            };
            line.steps(steps);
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
            Ok(PyLine {
                at: self.last_artist(py, axes),
            })
        })
    }
}
