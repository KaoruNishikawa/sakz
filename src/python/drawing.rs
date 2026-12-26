//! `Drawing`, which holds the paths and nodes behind `sakz.tikz.Canvas`.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::artists::drawing::{Anchor, Arrows, DrawPath, Node, NodeShape, Segment, Stroke};
use crate::artists::{Drawing, FigureInset};
use crate::figure::Figure;

use super::args::{parse, parse_linestyle, ColorArg, TextArg};
use super::figure::{check_dpi, PyFigure};

/// Paths, nodes and figures in centimeters, built by `sakz.tikz.Canvas`, which
/// resolves coordinates and styles and passes plain points and options here.
#[pyclass(name = "Drawing", module = "sakz")]
pub struct PyDrawing {
    pub(super) inner: Drawing,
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
            inner: Drawing::centimeters(),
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
        text, at, *, anchor, fontsize, color, shape, padding, minimum_size,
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
        padding: Option<f64>,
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
        if let Some(sep) = padding {
            node.padding(sep);
        }
        if let Some(stroke) = stroke(draw, linewidth, linestyle)? {
            node.draw(stroke);
        }
        if let Some(fill) = fill {
            node.fill(fill.to_color()?);
        }
        Ok(self.inner.add_node(node))
    }

    /// Add `figure` as it is now, its `anchor` at `at`, with a unit right and
    /// up in it going to `x_vector` and `y_vector`.
    #[pyo3(signature = (figure, at, *, anchor, x_vector, y_vector))]
    fn add_figure(
        &mut self,
        figure: PyRef<'_, PyFigure>,
        at: (f64, f64),
        anchor: &str,
        x_vector: (f64, f64),
        y_vector: (f64, f64),
    ) -> PyResult<()> {
        let mut inset = FigureInset::new(figure.inner.clone(), at);
        inset
            .anchor(parse::<Anchor>(anchor)?)
            .basis(x_vector, y_vector);
        self.inner.add_figure(inset);
        Ok(())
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
