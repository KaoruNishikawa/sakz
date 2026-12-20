use std::str::FromStr;

use super::Color;
use crate::error::{Error, Result};

/// The dash pattern of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
}

impl Dash {
    /// The SVG `stroke-dasharray` for a line of the given width in pixels, or
    /// `None` for a solid line. Patterns scale with the width, as in matplotlib.
    pub(crate) fn dasharray(&self, width: f64) -> Option<String> {
        let pattern: &[f64] = match self {
            Dash::Solid => return None,
            Dash::Dashed => &[3.7, 1.6],
            Dash::Dotted => &[1.0, 1.65],
            Dash::DashDot => &[6.4, 1.6, 1.0, 1.6],
        };
        let w = width.max(1.0);
        Some(
            pattern
                .iter()
                .map(|v| crate::artists::px(v * w).to_string())
                .collect::<Vec<_>>()
                .join(" "),
        )
    }
}

impl FromStr for Dash {
    type Err = Error;

    /// Parse a matplotlib line style: `"-"`, `"--"`, `":"`, `"-."`, or their
    /// names `"solid"`, `"dashed"`, `"dotted"`, `"dashdot"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "-" | "solid" => Ok(Dash::Solid),
            "--" | "dashed" => Ok(Dash::Dashed),
            ":" | "dotted" => Ok(Dash::Dotted),
            "-." | "dashdot" => Ok(Dash::DashDot),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid line style"
            ))),
        }
    }
}

/// How a line is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineStyle {
    pub color: Color,
    /// Width in points.
    pub width: f64,
    pub dash: Dash,
}

impl LineStyle {
    pub fn new(color: impl Into<Color>, width: f64) -> Self {
        Self {
            color: color.into(),
            width,
            dash: Dash::Solid,
        }
    }

    pub fn dash(mut self, dash: Dash) -> Self {
        self.dash = dash;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_scales_dashes() {
        assert_eq!("--".parse::<Dash>().unwrap(), Dash::Dashed);
        assert!("~".parse::<Dash>().is_err());
        assert_eq!(Dash::Dashed.dasharray(2.0).unwrap(), "7.4 3.2");
        assert_eq!(Dash::Solid.dasharray(2.0), None);
    }
}
