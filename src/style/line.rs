use std::str::FromStr;

use super::{Color, Marker};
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

/// Where a step plot changes its value, as matplotlib's `where`: the value
/// is the last coordinate of each point, y in 2D and z in 3D, and the
/// others its position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Steps {
    /// At the start of each interval: the value of a point holds from the
    /// point before it.
    #[default]
    Pre,
    /// At the end of each interval: the value of a point holds until the
    /// point after it.
    Post,
    /// Halfway between points.
    Mid,
}

impl FromStr for Steps {
    type Err = Error;

    /// Parse `"pre"`, `"post"` or `"mid"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "pre" => Ok(Steps::Pre),
            "post" => Ok(Steps::Post),
            "mid" => Ok(Steps::Mid),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid step position; use 'pre', 'post' or 'mid'"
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

/// A matplotlib format string, such as `"r--o"`: a color, a line style and
/// a marker, each optional, in any order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineFormat {
    pub color: Option<Color>,
    pub dash: Option<Dash>,
    pub marker: Option<Marker>,
}

impl LineFormat {
    /// Whether the line is drawn. As in matplotlib, a format with a marker
    /// and no line style draws the markers only.
    pub fn has_line(&self) -> bool {
        self.dash.is_some() || self.marker.is_none()
    }
}

impl FromStr for LineFormat {
    type Err = Error;

    /// Parse a format string. A whole color name, such as `"tab:blue"`, is
    /// also read as a color; `"1"` is a marker, not a gray level.
    fn from_str(fmt: &str) -> Result<Self> {
        let invalid =
            |why: &str| Error::InvalidArgument(format!("'{fmt}' is not a valid format: {why}"));
        // NOTE: Single letters are read below, and integers are markers
        let whole_color = fmt.chars().count() > 1 && fmt.parse::<i64>().is_err();
        if let Some(color) = whole_color.then(|| Color::parse(fmt).ok()).flatten() {
            return Ok(Self {
                color: Some(color),
                ..Self::default()
            });
        }

        let mut format = Self::default();
        let mut rest = fmt;
        while !rest.is_empty() {
            let dash = ["--", "-.", "-", ":"]
                .into_iter()
                .find(|code| rest.starts_with(code));
            if let Some(code) = dash {
                if format.dash.is_some() {
                    return Err(invalid("two line styles"));
                }
                format.dash = Some(code.parse()?);
                rest = &rest[code.len()..];
                continue;
            }
            let c = rest.chars().next().expect("rest is not empty");
            if c == 'C' {
                let digits = rest[1..].chars().take_while(char::is_ascii_digit).count();
                if digits > 0 {
                    if format.color.is_some() {
                        return Err(invalid("two colors"));
                    }
                    format.color = Some(Color::parse(&rest[..1 + digits])?);
                    rest = &rest[1 + digits..];
                    continue;
                }
            }
            let code = &rest[..c.len_utf8()];
            if "bgrcmykw".contains(c) {
                if format.color.is_some() {
                    return Err(invalid("two colors"));
                }
                format.color = Some(Color::parse(code)?);
            } else if let Ok(marker) = code.parse::<Marker>() {
                if format.marker.is_some() {
                    return Err(invalid("two markers"));
                }
                format.marker = Some(marker);
            } else {
                return Err(invalid(&format!("unknown code '{code}'")));
            }
            rest = &rest[code.len()..];
        }
        Ok(format)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_format_strings() {
        let f: LineFormat = "r--o".parse().unwrap();
        assert_eq!(f.color, Some(Color::parse("r").unwrap()));
        assert_eq!(f.dash, Some(Dash::Dashed));
        assert_eq!(f.marker, Some(Marker::Circle));
        assert!(f.has_line());

        let f: LineFormat = "o".parse().unwrap();
        assert!(!f.has_line());
        let f: LineFormat = "C1-.".parse().unwrap();
        assert_eq!(f.color, Some(crate::style::TAB10[1]));
        assert_eq!(f.dash, Some(Dash::DashDot));
        // NOTE: "1" is the tri-down marker; a whole name is a color
        assert_eq!(
            "1".parse::<LineFormat>().unwrap().marker,
            Some(Marker::TriDown)
        );
        let f: LineFormat = "tab:green".parse().unwrap();
        assert_eq!(f.color, Some(crate::style::TAB10[2]));
        assert!(f.has_line());

        assert!("r-g".parse::<LineFormat>().is_err());
        assert!("--:".parse::<LineFormat>().is_err());
        assert!("q".parse::<LineFormat>().is_err());
    }

    #[test]
    fn parses_and_scales_dashes() {
        assert_eq!("--".parse::<Dash>().unwrap(), Dash::Dashed);
        assert!("~".parse::<Dash>().is_err());
        assert_eq!(Dash::Dashed.dasharray(2.0).unwrap(), "7.4 3.2");
        assert_eq!(Dash::Solid.dasharray(2.0), None);
    }
}
