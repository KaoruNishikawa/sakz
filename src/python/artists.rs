//! Handles to the artists of a figure: `Line`, `Scatter`, `Bar`, `Bar3D`,
//! `Heatmap`, `Heatmap3D`, `Histogram`, `Histogram3D`, `Contour`, `Contour3D`,
//! `Surface`, `Quiver`, `Quiver3D`, `Streamplot`, `Streamplot3D` and
//! `Colorbar`.

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::style::Colormap;
use crate::style::Dash;
use crate::{
    Artist, Bar, Bar3D, BoxPlot, BoxPlot3D, BoxStatistics, Contour, Contour3D, Heatmap, Heatmap3D,
    Histogram, Histogram3D, Line, Mesh, Quiver, Quiver3D, Scatter, Streamplot, Streamplot3D,
    Surface,
};

use super::args::{
    check_alpha, check_not_negative, parse, parse_linestyle, parse_marker, style_label, ColorArg,
    TextArg,
};
use super::figure::PyFigure;

/// Where an artist is: the `artist`-th of the `axes`-th axes of a figure.
pub(super) struct ArtistRef {
    pub(super) figure: Py<PyFigure>,
    pub(super) generation: u64,
    pub(super) axes: usize,
    pub(super) artist: usize,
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

/// A line, returned by `Axes.line`.
#[pyclass(name = "Line", module = "sakz")]
pub struct PyLine {
    pub(super) at: ArtistRef,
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

    fn set_linewidth(&self, py: Python<'_>, width: f64) -> PyResult<()> {
        check_not_negative("linewidth", Some(width))?;
        self.with(py, |line| {
            line.linewidth(width);
        })
    }

    fn set_linestyle(&self, py: Python<'_>, style: &str) -> PyResult<()> {
        let dash = parse_linestyle(style)?;
        self.with(py, |line| {
            line.linestyle(dash);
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

    fn set_markersize(&self, py: Python<'_>, size: f64) -> PyResult<()> {
        check_not_negative("markersize", Some(size))?;
        self.with(py, |line| {
            line.markersize(size);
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
    pub(super) at: ArtistRef,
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

    fn set_colormap(&self, py: Python<'_>, colormap: &str) -> PyResult<()> {
        let colormap = Colormap::named(colormap)?;
        self.with(py, |s| {
            s.colormap(colormap);
        })
    }

    /// The values mapped to the ends of the colormap; `None` for an end keeps
    /// it at the lowest or highest value.
    #[pyo3(signature = (min=None, max=None))]
    fn set_color_range(&self, py: Python<'_>, min: Option<f64>, max: Option<f64>) -> PyResult<()> {
        self.with(py, |s| {
            s.color_range(min, max);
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
    pub(super) at: ArtistRef,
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

/// A histogram, returned by `Axes.histogram`.
#[pyclass(name = "Histogram", module = "sakz")]
pub struct PyHistogram {
    pub(super) at: ArtistRef,
}

impl PyHistogram {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Histogram) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyHistogram {
    /// The edges of the bins, one more than there are bins.
    fn get_edges(&self, py: Python<'_>) -> PyResult<Vec<f64>> {
        self.with(py, |h| h.edges().to_vec())
    }

    /// The height of each bin.
    fn get_heights(&self, py: Python<'_>) -> PyResult<Vec<f64>> {
        self.with(py, |h| h.heights().to_vec())
    }

    fn get_label(&self, py: Python<'_>) -> PyResult<Option<String>> {
        self.with(py, |h| Artist::label(h).map(str::to_owned))
    }

    fn set_label(&self, py: Python<'_>, label: TextArg) -> PyResult<()> {
        self.with(py, |h| {
            h.label(label.0);
        })
    }

    fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |h| {
            h.color(color);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |h| {
            h.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |h| {
            h.zorder(level);
        })
    }

    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |h| h.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |h| format!("<Histogram of {} bins>", h.len()))
    }
}

/// A 3D histogram, returned by `Axes.histogram` given x and y.
#[pyclass(name = "Histogram3D", module = "sakz")]
pub struct PyHistogram3D {
    pub(super) at: ArtistRef,
}

impl PyHistogram3D {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Histogram3D) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyHistogram3D {
    /// The edges of the bins along x, one more than there are bins.
    fn get_x_edges(&self, py: Python<'_>) -> PyResult<Vec<f64>> {
        self.with(py, |h| h.x_edges().to_vec())
    }

    /// The edges of the bins along y, one more than there are bins.
    fn get_y_edges(&self, py: Python<'_>) -> PyResult<Vec<f64>> {
        self.with(py, |h| h.y_edges().to_vec())
    }

    /// The height of each bin: a row for each bin along y, with a height for
    /// each bin along x.
    fn get_heights(&self, py: Python<'_>) -> PyResult<Vec<Vec<f64>>> {
        self.with(py, |h| h.heights().to_vec())
    }

    fn get_label(&self, py: Python<'_>) -> PyResult<Option<String>> {
        self.with(py, |h| Artist::label(h).map(str::to_owned))
    }

    fn set_label(&self, py: Python<'_>, label: TextArg) -> PyResult<()> {
        self.with(py, |h| {
            h.label(label.0);
        })
    }

    fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |h| {
            h.color(color);
        })
    }

    fn set_colormap(&self, py: Python<'_>, colormap: &str) -> PyResult<()> {
        let colormap = Colormap::named(colormap)?;
        self.with(py, |h| {
            h.colormap(colormap);
        })
    }

    #[pyo3(signature = (min=None, max=None))]
    fn set_color_range(&self, py: Python<'_>, min: Option<f64>, max: Option<f64>) -> PyResult<()> {
        self.with(py, |h| {
            h.color_range(min, max);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |h| {
            h.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |h| {
            h.zorder(level);
        })
    }

    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |h| h.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |h| {
            let (nx, ny) = (h.x_edges().len() - 1, h.y_edges().len() - 1);
            format!("<Histogram3D of {nx} by {ny} bins>")
        })
    }
}

/// 3D bars, returned by `Axes.bar3d`.
#[pyclass(name = "Bar3D", module = "sakz")]
pub struct PyBar3D {
    pub(super) at: ArtistRef,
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

    fn set_colormap(&self, py: Python<'_>, colormap: &str) -> PyResult<()> {
        let colormap = Colormap::named(colormap)?;
        self.with(py, |b| {
            b.colormap(colormap);
        })
    }

    /// The heights mapped to the ends of the colormap; `None` for an end keeps
    /// it at the lowest or highest height.
    #[pyo3(signature = (min=None, max=None))]
    fn set_color_range(&self, py: Python<'_>, min: Option<f64>, max: Option<f64>) -> PyResult<()> {
        self.with(py, |b| {
            b.color_range(min, max);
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

/// `statistics` as a dictionary, or `None` for a set with no finite values.
fn statistics_dict<'py>(
    py: Python<'py>,
    statistics: Option<BoxStatistics>,
) -> PyResult<Option<Bound<'py, PyDict>>> {
    let Some(s) = statistics else {
        return Ok(None);
    };
    let dict = PyDict::new(py);
    dict.set_item("median", s.median)?;
    dict.set_item("quartiles", s.quartiles)?;
    dict.set_item("whiskers", s.whiskers)?;
    dict.set_item("outliers", s.outliers)?;
    Ok(Some(dict))
}

/// A box plot, returned by `Axes.boxplot`.
#[pyclass(name = "BoxPlot", module = "sakz")]
pub struct PyBoxPlot {
    pub(super) at: ArtistRef,
}

impl PyBoxPlot {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut BoxPlot) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyBoxPlot {
    /// What each box shows: its median, quartiles, whisker ends and
    /// outliers, or `None` for a set with no finite values.
    fn get_statistics<'py>(&self, py: Python<'py>) -> PyResult<Vec<Option<Bound<'py, PyDict>>>> {
        self.with(py, |b| b.statistics())?
            .into_iter()
            .map(|s| statistics_dict(py, s))
            .collect()
    }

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

    fn set_edgecolor(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |b| {
            b.edgecolor(color);
        })
    }

    fn set_linewidth(&self, py: Python<'_>, width: f64) -> PyResult<()> {
        check_not_negative("linewidth", Some(width))?;
        self.with(py, |b| {
            b.linewidth(width);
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

    /// The number of boxes, one for each set of values.
    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |b| b.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |b| format!("<BoxPlot of {} boxes>", b.len()))
    }
}

/// A 3D box plot, returned by `Axes.boxplot`.
#[pyclass(name = "BoxPlot3D", module = "sakz")]
pub struct PyBoxPlot3D {
    pub(super) at: ArtistRef,
}

impl PyBoxPlot3D {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut BoxPlot3D) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyBoxPlot3D {
    /// What each box shows, in rows as the sets of values are: its median,
    /// quartiles, whisker ends and outliers, or `None` for a set with no
    /// finite values.
    #[allow(clippy::type_complexity)]
    fn get_statistics<'py>(
        &self,
        py: Python<'py>,
    ) -> PyResult<Vec<Vec<Option<Bound<'py, PyDict>>>>> {
        self.with(py, |b| b.statistics())?
            .into_iter()
            .map(|row| row.into_iter().map(|s| statistics_dict(py, s)).collect())
            .collect()
    }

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

    fn set_edgecolor(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |b| {
            b.edgecolor(color);
        })
    }

    fn set_linewidth(&self, py: Python<'_>, width: f64) -> PyResult<()> {
        check_not_negative("linewidth", Some(width))?;
        self.with(py, |b| {
            b.linewidth(width);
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

    /// The number of boxes, one for each point of the grid.
    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |b| b.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |b| format!("<BoxPlot3D of {} boxes>", b.len()))
    }
}

/// A heatmap, returned by `Axes.heatmap`.
#[pyclass(name = "Heatmap", module = "sakz")]
pub struct PyHeatmap {
    pub(super) at: ArtistRef,
}

impl PyHeatmap {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Heatmap) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyHeatmap {
    fn set_colormap(&self, py: Python<'_>, colormap: &str) -> PyResult<()> {
        let colormap = Colormap::named(colormap)?;
        self.with(py, |h| {
            h.colormap(colormap);
        })
    }

    /// The values mapped to the ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest value.
    #[pyo3(signature = (min=None, max=None))]
    fn set_color_range(&self, py: Python<'_>, min: Option<f64>, max: Option<f64>) -> PyResult<()> {
        self.with(py, |h| {
            h.color_range(min, max);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |h| {
            h.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |h| {
            h.zorder(level);
        })
    }

    /// The number of cells.
    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |h| h.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |h| format!("<Heatmap of {} cells>", h.len()))
    }
}

/// A 3D heatmap, returned by `Axes.heatmap`.
#[pyclass(name = "Heatmap3D", module = "sakz")]
pub struct PyHeatmap3D {
    pub(super) at: ArtistRef,
}

impl PyHeatmap3D {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Heatmap3D) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyHeatmap3D {
    fn set_colormap(&self, py: Python<'_>, colormap: &str) -> PyResult<()> {
        let colormap = Colormap::named(colormap)?;
        self.with(py, |h| {
            h.colormap(colormap);
        })
    }

    /// The values mapped to the ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest value.
    #[pyo3(signature = (min=None, max=None))]
    fn set_color_range(&self, py: Python<'_>, min: Option<f64>, max: Option<f64>) -> PyResult<()> {
        self.with(py, |h| {
            h.color_range(min, max);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |h| {
            h.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |h| {
            h.zorder(level);
        })
    }

    /// The number of cells.
    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |h| h.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |h| format!("<Heatmap3D of {} cells>", h.len()))
    }
}

/// A handle to a plot of a vector field, `$artist`, named `$name` in
/// Python, with the setters they share; `$what` names what it draws in its
/// `repr`.
macro_rules! vector_field_handle {
    ($handle:ident, $name:literal, $artist:ty, $doc:literal, $what:literal) => {
        #[doc = $doc]
        #[pyclass(name = $name, module = "sakz")]
        pub struct $handle {
            pub(super) at: ArtistRef,
        }

        impl $handle {
            fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut $artist) -> R) -> PyResult<R> {
                self.at.with(py, f)
            }
        }

        #[pymethods]
        impl $handle {
            fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
                let color = color.to_color()?;
                self.with(py, |a| {
                    a.color(color);
                })
            }

            /// Color through `colormap`: by the values if given, or else by
            /// how long the vectors are.
            fn set_colormap(&self, py: Python<'_>, colormap: &str) -> PyResult<()> {
                let colormap = Colormap::named(colormap)?;
                self.with(py, |a| {
                    a.colormap(colormap);
                })
            }

            /// The values mapped to the ends of the colormap; `None` for an
            /// end keeps it at the lowest or highest value.
            #[pyo3(signature = (min=None, max=None))]
            fn set_color_range(
                &self,
                py: Python<'_>,
                min: Option<f64>,
                max: Option<f64>,
            ) -> PyResult<()> {
                self.with(py, |a| {
                    a.color_range(min, max);
                })
            }

            fn set_linewidth(&self, py: Python<'_>, width: f64) -> PyResult<()> {
                check_not_negative("linewidth", Some(width))?;
                self.with(py, |a| {
                    a.linewidth(width);
                })
            }

            fn set_headsize(&self, py: Python<'_>, size: f64) -> PyResult<()> {
                check_not_negative("headsize", Some(size))?;
                self.with(py, |a| {
                    a.headsize(size);
                })
            }

            fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
                check_alpha(Some(alpha))?;
                self.with(py, |a| {
                    a.alpha(alpha);
                })
            }

            fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
                self.with(py, |a| {
                    <$artist>::zorder(a, level);
                })
            }

            fn __repr__(&self) -> String {
                format!("<{} of {}>", $name, $what)
            }
        }
    };
}

vector_field_handle!(
    PyQuiver,
    "Quiver",
    Quiver,
    "A quiver plot, returned by `Axes.quiver`.",
    "arrows"
);
vector_field_handle!(
    PyQuiver3D,
    "Quiver3D",
    Quiver3D,
    "A 3D quiver plot, returned by `Axes.quiver`.",
    "arrows in 3D"
);
vector_field_handle!(
    PyStreamplot,
    "Streamplot",
    Streamplot,
    "A stream plot, returned by `Axes.streamplot`.",
    "streamlines"
);
vector_field_handle!(
    PyStreamplot3D,
    "Streamplot3D",
    Streamplot3D,
    "A 3D stream plot, returned by `Axes.streamplot`.",
    "streamlines in 3D"
);

/// A contour plot, returned by `Axes.contour`.
#[pyclass(name = "Contour", module = "sakz")]
pub struct PyContour {
    pub(super) at: ArtistRef,
}

impl PyContour {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Contour) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyContour {
    /// The levels lines are drawn at and bands fill between, in order.
    fn get_levels(&self, py: Python<'_>) -> PyResult<Vec<f64>> {
        self.with(py, |c| c.level_values())
    }

    fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |c| {
            c.color(color);
        })
    }

    fn set_colormap(&self, py: Python<'_>, colormap: &str) -> PyResult<()> {
        let colormap = Colormap::named(colormap)?;
        self.with(py, |c| {
            c.colormap(colormap);
        })
    }

    /// The values mapped to the ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest level.
    #[pyo3(signature = (min=None, max=None))]
    fn set_color_range(&self, py: Python<'_>, min: Option<f64>, max: Option<f64>) -> PyResult<()> {
        self.with(py, |c| {
            c.color_range(min, max);
        })
    }

    fn set_linewidth(&self, py: Python<'_>, width: f64) -> PyResult<()> {
        check_not_negative("linewidth", Some(width))?;
        self.with(py, |c| {
            c.linewidth(width);
        })
    }

    fn set_linestyle(&self, py: Python<'_>, style: &str) -> PyResult<()> {
        let dash = parse::<Dash>(style)?;
        self.with(py, |c| {
            c.linestyle(dash);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |c| {
            c.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |c| {
            Contour::zorder(c, level);
        })
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |c| {
            format!("<Contour of {} levels>", c.level_values().len())
        })
    }
}

/// A 3D contour plot, returned by `Axes.contour3d`.
#[pyclass(name = "Contour3D", module = "sakz")]
pub struct PyContour3D {
    pub(super) at: ArtistRef,
}

impl PyContour3D {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Contour3D) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyContour3D {
    /// The levels lines are drawn at, in order.
    fn get_levels(&self, py: Python<'_>) -> PyResult<Vec<f64>> {
        self.with(py, |c| c.level_values())
    }

    fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |c| {
            c.color(color);
        })
    }

    fn set_colormap(&self, py: Python<'_>, colormap: &str) -> PyResult<()> {
        let colormap = Colormap::named(colormap)?;
        self.with(py, |c| {
            c.colormap(colormap);
        })
    }

    /// The values mapped to the ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest level.
    #[pyo3(signature = (min=None, max=None))]
    fn set_color_range(&self, py: Python<'_>, min: Option<f64>, max: Option<f64>) -> PyResult<()> {
        self.with(py, |c| {
            c.color_range(min, max);
        })
    }

    fn set_linewidth(&self, py: Python<'_>, width: f64) -> PyResult<()> {
        check_not_negative("linewidth", Some(width))?;
        self.with(py, |c| {
            c.linewidth(width);
        })
    }

    fn set_linestyle(&self, py: Python<'_>, style: &str) -> PyResult<()> {
        let dash = parse::<Dash>(style)?;
        self.with(py, |c| {
            c.linestyle(dash);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |c| {
            c.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |c| {
            Contour3D::zorder(c, level);
        })
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |c| {
            format!("<Contour3D of {} levels>", c.level_values().len())
        })
    }
}

/// A surface, returned by `Axes.surface`.
#[pyclass(name = "Surface", module = "sakz")]
pub struct PySurface {
    pub(super) at: ArtistRef,
}

impl PySurface {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Surface) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PySurface {
    fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |s| {
            s.color(color);
        })
    }

    fn set_colormap(&self, py: Python<'_>, colormap: &str) -> PyResult<()> {
        let colormap = Colormap::named(colormap)?;
        self.with(py, |s| {
            s.colormap(colormap);
        })
    }

    /// The heights mapped to the ends of the colormap; `None` for an end
    /// keeps it at the lowest or highest height.
    #[pyo3(signature = (min=None, max=None))]
    fn set_color_range(&self, py: Python<'_>, min: Option<f64>, max: Option<f64>) -> PyResult<()> {
        self.with(py, |s| {
            s.color_range(min, max);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |s| {
            s.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |s| {
            s.zorder(level);
        })
    }

    /// The number of faces.
    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |s| s.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |s| format!("<Surface of {} faces>", s.len()))
    }
}

/// A mesh over a grid, returned by `Axes.mesh`.
#[pyclass(name = "Mesh", module = "sakz")]
pub struct PyMesh {
    pub(super) at: ArtistRef,
}

impl PyMesh {
    fn with<R>(&self, py: Python<'_>, f: impl FnOnce(&mut Mesh) -> R) -> PyResult<R> {
        self.at.with(py, f)
    }
}

#[pymethods]
impl PyMesh {
    fn set_color(&self, py: Python<'_>, color: ColorArg) -> PyResult<()> {
        let color = color.to_color()?;
        self.with(py, |m| {
            m.color(color);
        })
    }

    fn set_linewidth(&self, py: Python<'_>, width: f64) -> PyResult<()> {
        check_not_negative("linewidth", Some(width))?;
        self.with(py, |m| {
            m.linewidth(width);
        })
    }

    fn set_alpha(&self, py: Python<'_>, alpha: f64) -> PyResult<()> {
        check_alpha(Some(alpha))?;
        self.with(py, |m| {
            m.alpha(alpha);
        })
    }

    fn set_zorder(&self, py: Python<'_>, level: f64) -> PyResult<()> {
        self.with(py, |m| {
            m.zorder(level);
        })
    }

    /// The number of points of the grid.
    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        self.with(py, |m| m.len())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.with(py, |m| format!("<Mesh of {} points>", m.len()))
    }
}

/// A colorbar, returned by `Figure.colorbar`.
#[pyclass(name = "Colorbar", module = "sakz")]
pub struct PyColorbar {
    pub(super) figure: Py<PyFigure>,
    pub(super) generation: u64,
    pub(super) axes: usize,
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
