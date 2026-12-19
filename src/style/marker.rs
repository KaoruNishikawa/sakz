use std::f64::consts::PI;
use std::fmt::Write;
use std::str::FromStr;

use crate::artists::px;
use crate::error::{Error, Result};

/// The shape drawn at each data point, with matplotlib's names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Marker {
    /// `"o"`
    #[default]
    Circle,
    /// `"."`, a small circle.
    Point,
    /// `","`, a single pixel whatever the size.
    Pixel,
    /// `"s"`
    Square,
    /// `"D"`
    Diamond,
    /// `"d"`
    ThinDiamond,
    /// `"^"`
    TriangleUp,
    /// `"v"`
    TriangleDown,
    /// `"<"`
    TriangleLeft,
    /// `">"`
    TriangleRight,
    /// `"p"`
    Pentagon,
    /// `"h"`, with a vertex at the top.
    Hexagon,
    /// `"H"`, with a flat top.
    Hexagon2,
    /// `"8"`
    Octagon,
    /// `"*"`
    Star,
    /// `"P"`, a filled plus.
    PlusFilled,
    /// `"X"`, a filled cross.
    CrossFilled,
    /// `"+"`, drawn with lines only.
    Plus,
    /// `"x"`, drawn with lines only.
    Cross,
    /// `"|"`
    VLine,
    /// `"_"`
    HLine,
    /// `"1"`
    TriDown,
    /// `"2"`
    TriUp,
    /// `"3"`
    TriLeft,
    /// `"4"`
    TriRight,
}

impl Marker {
    /// Whether the marker is drawn with lines only, without a fill.
    pub fn is_filled(&self) -> bool {
        !matches!(
            self,
            Marker::Plus
                | Marker::Cross
                | Marker::VLine
                | Marker::HLine
                | Marker::TriDown
                | Marker::TriUp
                | Marker::TriLeft
                | Marker::TriRight
        )
    }

    /// SVG path data of the marker outline, `size` pixels across, centered
    /// at the origin.
    pub(crate) fn path(&self, size: f64) -> String {
        match self {
            Marker::Circle => circle(0.5 * size),
            Marker::Point => circle(0.25 * size),
            Marker::Pixel => polygon(&[(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)], 1.0),
            Marker::Square => polygon(&regular(4, 0.5 * 2f64.sqrt(), 45.0), size),
            Marker::Diamond => polygon(&regular(4, 0.5 * 2f64.sqrt(), 90.0), size),
            Marker::ThinDiamond => {
                let points: Vec<_> = regular(4, 0.5 * 2f64.sqrt(), 90.0)
                    .into_iter()
                    .map(|(x, y)| (0.6 * x, y))
                    .collect();
                polygon(&points, size)
            }
            Marker::TriangleUp => polygon(&triangle(0.0), size),
            Marker::TriangleLeft => polygon(&triangle(90.0), size),
            Marker::TriangleDown => polygon(&triangle(180.0), size),
            Marker::TriangleRight => polygon(&triangle(270.0), size),
            Marker::Pentagon => polygon(&regular(5, 0.5, 90.0), size),
            Marker::Hexagon => polygon(&regular(6, 0.5, 90.0), size),
            Marker::Hexagon2 => polygon(&regular(6, 0.5, 0.0), size),
            Marker::Octagon => polygon(&regular(8, 0.5, 22.5), size),
            Marker::Star => polygon(&star(), size),
            Marker::PlusFilled => polygon(&plus_outline(0.0), size),
            Marker::CrossFilled => polygon(&plus_outline(45.0), size),
            Marker::Plus => lines(
                &[((-0.5, 0.0), (0.5, 0.0)), ((0.0, -0.5), (0.0, 0.5))],
                size,
            ),
            Marker::Cross => lines(
                &[((-0.5, -0.5), (0.5, 0.5)), ((-0.5, 0.5), (0.5, -0.5))],
                size,
            ),
            Marker::VLine => lines(&[((0.0, -0.5), (0.0, 0.5))], size),
            Marker::HLine => lines(&[((-0.5, 0.0), (0.5, 0.0))], size),
            Marker::TriDown => spokes(270.0, size),
            Marker::TriUp => spokes(90.0, size),
            Marker::TriLeft => spokes(180.0, size),
            Marker::TriRight => spokes(0.0, size),
        }
    }
}

impl FromStr for Marker {
    type Err = Error;

    /// Parse a matplotlib marker code, such as `"o"` or `"^"`.
    fn from_str(s: &str) -> Result<Self> {
        Ok(match s {
            "o" => Marker::Circle,
            "." => Marker::Point,
            "," => Marker::Pixel,
            "s" => Marker::Square,
            "D" => Marker::Diamond,
            "d" => Marker::ThinDiamond,
            "^" => Marker::TriangleUp,
            "v" => Marker::TriangleDown,
            "<" => Marker::TriangleLeft,
            ">" => Marker::TriangleRight,
            "p" => Marker::Pentagon,
            "h" => Marker::Hexagon,
            "H" => Marker::Hexagon2,
            "8" => Marker::Octagon,
            "*" => Marker::Star,
            "P" => Marker::PlusFilled,
            "X" => Marker::CrossFilled,
            "+" => Marker::Plus,
            "x" => Marker::Cross,
            "|" => Marker::VLine,
            "_" => Marker::HLine,
            "1" => Marker::TriDown,
            "2" => Marker::TriUp,
            "3" => Marker::TriLeft,
            "4" => Marker::TriRight,
            _ => {
                return Err(Error::InvalidArgument(format!(
                    "'{s}' is not a valid marker"
                )))
            }
        })
    }
}

/// Converts a matplotlib marker code.
///
/// # Panics
///
/// Panics if the code is not a valid marker. Parse it with [`str::parse`]
/// to handle the error instead.
impl From<&str> for Marker {
    fn from(code: &str) -> Self {
        code.parse().unwrap_or_else(|err| panic!("{err}"))
    }
}

type Point = (f64, f64);

/// Vertices of a regular polygon, with the first one at `start` degrees
/// counterclockwise from the positive x axis.
fn regular(n: usize, radius: f64, start: f64) -> Vec<Point> {
    (0..n)
        .map(|i| {
            let angle = (start + 360.0 * i as f64 / n as f64).to_radians();
            (radius * angle.cos(), radius * angle.sin())
        })
        .collect()
}

fn rotate((x, y): Point, degrees: f64) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

/// A triangle pointing up, then rotated counterclockwise.
fn triangle(degrees: f64) -> Vec<Point> {
    [(0.0, 0.5), (-0.5, -0.5), (0.5, -0.5)]
        .into_iter()
        .map(|p| rotate(p, degrees))
        .collect()
}

fn star() -> Vec<Point> {
    let inner = 0.5 * 0.381966;
    (0..10)
        .map(|i| {
            let radius = if i % 2 == 0 { 0.5 } else { inner };
            let angle = PI / 2.0 + PI * i as f64 / 5.0;
            (radius * angle.cos(), radius * angle.sin())
        })
        .collect()
}

/// The outline of a plus whose arms are a third of its size thick.
fn plus_outline(degrees: f64) -> Vec<Point> {
    let (a, b) = (0.5, 0.5 / 3.0);
    [
        (b, a),
        (b, b),
        (a, b),
        (a, -b),
        (b, -b),
        (b, -a),
        (-b, -a),
        (-b, -b),
        (-a, -b),
        (-a, b),
        (-b, b),
        (-b, a),
    ]
    .into_iter()
    .map(|p| rotate(p, degrees))
    .collect()
}

/// Three lines from the center, the first at `start` degrees.
fn spokes(start: f64, size: f64) -> String {
    let segments: Vec<(Point, Point)> = regular(3, 0.5, start)
        .into_iter()
        .map(|end| ((0.0, 0.0), end))
        .collect();
    lines(&segments, size)
}

/// Format a point scaled to pixels. The y axis is flipped, since marker
/// shapes are defined with y up.
fn point((x, y): Point, scale: f64) -> String {
    format!("{},{}", px(x * scale), px(-y * scale))
}

fn polygon(points: &[Point], scale: f64) -> String {
    let mut d = String::new();
    for (i, p) in points.iter().enumerate() {
        let command = if i == 0 { 'M' } else { 'L' };
        write!(d, "{command}{}", point(*p, scale)).expect("writing to a String");
    }
    d.push('Z');
    d
}

fn lines(segments: &[(Point, Point)], scale: f64) -> String {
    segments
        .iter()
        .map(|(a, b)| format!("M{}L{}", point(*a, scale), point(*b, scale)))
        .collect()
}

fn circle(radius: f64) -> String {
    let r = px(radius);
    format!("M{r},0A{r},{r} 0 1 0 {},0A{r},{r} 0 1 0 {r},0Z", -r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_codes() {
        assert_eq!("^".parse::<Marker>().unwrap(), Marker::TriangleUp);
        assert_eq!(Marker::from("X"), Marker::CrossFilled);
        assert!("?".parse::<Marker>().is_err());
    }

    #[test]
    fn draws_square_of_given_size() {
        assert_eq!(Marker::Square.path(10.0), "M5,-5L-5,-5L-5,5L5,5Z");
    }

    #[test]
    fn draws_line_markers_unfilled() {
        assert!(!Marker::Plus.is_filled());
        assert_eq!(Marker::Plus.path(10.0), "M-5,0L5,0M0,5L0,-5");
    }

    #[test]
    fn keeps_pixel_size_fixed() {
        assert_eq!(Marker::Pixel.path(100.0), Marker::Pixel.path(1.0));
    }
}
