//! Python bindings, built with the `python` feature into `sakz._sakz`.
//!
//! The classes mirror matplotlib's: a [`PyFigure`](figure::PyFigure) owns
//! the Rust [`Figure`](crate::Figure), and [`PyAxes`](axes::PyAxes) and the
//! artist handles in [`artists`] point into it.
//! [`PyDrawing`](drawing::PyDrawing) holds the paths and nodes behind
//! `sakz.tikz.Canvas`. Arguments are checked in [`args`], so that invalid
//! input raises a Python exception instead of reaching a panicking Rust
//! setter.

mod args;
mod artists;
mod axes;
mod drawing;
mod figure;

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;

use crate::error::Error;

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

#[pymodule]
mod _sakz {
    #[pymodule_export]
    use super::artists::{
        PyBar, PyBar3D, PyBoxPlot, PyBoxPlot3D, PyColorbar, PyContour, PyContour3D, PyHeatmap,
        PyHeatmap3D, PyHistogram, PyHistogram3D, PyLine, PyMesh, PyQuiver, PyQuiver3D, PyScatter,
        PyStreamplot, PyStreamplot3D, PySurface,
    };
    #[pymodule_export]
    use super::axes::PyAxes;
    #[pymodule_export]
    use super::drawing::PyDrawing;
    #[pymodule_export]
    use super::figure::{preview_format, PyFigure};
}
