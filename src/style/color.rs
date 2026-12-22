use std::fmt;
use std::str::FromStr;

use crate::error::{Error, Result};

/// An RGBA color whose components are in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

/// The default color cycle, same as matplotlib's `tab10`.
pub const TAB10: [Color; 10] = [
    Color::from_hex(0x1f77b4),
    Color::from_hex(0xff7f0e),
    Color::from_hex(0x2ca02c),
    Color::from_hex(0xd62728),
    Color::from_hex(0x9467bd),
    Color::from_hex(0x8c564b),
    Color::from_hex(0xe377c2),
    Color::from_hex(0x7f7f7f),
    Color::from_hex(0xbcbd22),
    Color::from_hex(0x17becf),
];

impl Color {
    pub const BLACK: Color = Color::rgb(0.0, 0.0, 0.0);
    pub const WHITE: Color = Color::rgb(1.0, 1.0, 1.0);
    pub const TRANSPARENT: Color = Color::rgba(0.0, 0.0, 0.0, 0.0);

    pub const fn rgb(r: f64, g: f64, b: f64) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub const fn rgba(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }

    /// Create an opaque color from a `0xRRGGBB` value.
    pub const fn from_hex(hex: u32) -> Self {
        Self::rgb(
            ((hex >> 16) & 0xff) as f64 / 255.0,
            ((hex >> 8) & 0xff) as f64 / 255.0,
            (hex & 0xff) as f64 / 255.0,
        )
    }

    /// Parse a color specification, in any of the forms matplotlib accepts:
    ///
    /// - hex: `"#rgb"`, `"#rgba"`, `"#rrggbb"`, `"#rrggbbaa"`
    /// - a name: `"red"`, `"tab:blue"`, single letters `"r"`, `"k"`, ...
    /// - the n-th color of the default cycle: `"C0"` to `"C9"`
    /// - a gray level: `"0.5"`
    /// - `"none"`, which is fully transparent
    /// - a TikZ mix: `"red!30"` is 30% red and 70% white, and `"red!30!blue"`
    ///   30% red and 70% blue; mixes go on from the left, as `"red!30!blue!50"`
    pub fn parse(spec: &str) -> Result<Self> {
        let s = spec.trim().to_ascii_lowercase();
        let invalid = || Error::InvalidArgument(format!("'{spec}' is not a valid color"));

        if s.contains('!') {
            return Self::parse_mix(&s).ok_or_else(invalid);
        }

        if let Some(hex) = s.strip_prefix('#') {
            return Self::parse_hex(hex).ok_or_else(invalid);
        }
        if let Some(index) = s.strip_prefix('c') {
            if let Ok(i) = index.parse::<usize>() {
                return Ok(TAB10[i % TAB10.len()]);
            }
        }
        if let Ok(level) = s.parse::<f64>() {
            if (0.0..=1.0).contains(&level) {
                return Ok(Self::rgb(level, level, level));
            }
            return Err(invalid());
        }
        if s == "none" {
            return Ok(Self::TRANSPARENT);
        }
        named_color(&s).map(Self::from_hex).ok_or_else(invalid)
    }

    /// A TikZ color mix, such as `red!30!blue`.
    fn parse_mix(spec: &str) -> Option<Self> {
        let mut parts = spec.split('!');
        let mut color = Self::parse(parts.next()?).ok()?;
        while let Some(percent) = parts.next() {
            let percent: f64 = percent.trim().parse().ok()?;
            if !(0.0..=100.0).contains(&percent) {
                return None;
            }
            let other = match parts.next() {
                Some(other) => Self::parse(other).ok()?,
                None => Self::WHITE,
            };
            color = other.mix(color, percent / 100.0);
        }
        Some(color)
    }

    fn parse_hex(hex: &str) -> Option<Self> {
        if !hex.is_ascii() {
            return None;
        }
        let digit = |i: usize, width: usize| -> Option<f64> {
            let v = u8::from_str_radix(&hex[i * width..(i + 1) * width], 16).ok()?;
            Some(if width == 1 { v * 17 } else { v } as f64 / 255.0)
        };
        let (width, n) = match hex.len() {
            3 => (1, 3),
            4 => (1, 4),
            6 => (2, 3),
            8 => (2, 4),
            _ => return None,
        };
        let a = if n == 4 { digit(3, width)? } else { 1.0 };
        Some(Self::rgba(
            digit(0, width)?,
            digit(1, width)?,
            digit(2, width)?,
            a,
        ))
    }

    /// The same color with its alpha replaced.
    pub fn with_alpha(self, alpha: f64) -> Self {
        Self {
            a: alpha.clamp(0.0, 1.0),
            ..self
        }
    }

    /// Linear interpolation between `self` (`t = 0`) and `other` (`t = 1`).
    pub fn mix(self, other: Color, t: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Self::rgba(
            mix(self.r, other.r),
            mix(self.g, other.g),
            mix(self.b, other.b),
            mix(self.a, other.a),
        )
    }

    pub fn is_transparent(&self) -> bool {
        self.a <= 0.0
    }

    /// The color as `#rrggbb`, ignoring alpha. Use with an SVG opacity
    /// attribute to keep alpha.
    pub fn to_hex_rgb(&self) -> String {
        let [r, g, b] = self.rgb8();
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// The red, green and blue channels, from 0 to 255.
    pub(crate) fn rgb8(&self) -> [u8; 3] {
        let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        [c(self.r), c(self.g), c(self.b)]
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        write!(
            f,
            "#{:02x}{:02x}{:02x}{:02x}",
            c(self.r),
            c(self.g),
            c(self.b),
            c(self.a)
        )
    }
}

impl FromStr for Color {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::parse(s)
    }
}

/// Converts a color specification string.
///
/// # Panics
///
/// Panics if the string is not a valid color. Use [`Color::parse`] to handle
/// the error instead.
impl From<&str> for Color {
    fn from(spec: &str) -> Self {
        Self::parse(spec).unwrap_or_else(|err| panic!("{err}"))
    }
}

impl From<&String> for Color {
    fn from(spec: &String) -> Self {
        Self::from(spec.as_str())
    }
}

impl From<(f64, f64, f64)> for Color {
    fn from((r, g, b): (f64, f64, f64)) -> Self {
        Self::rgb(r, g, b)
    }
}

impl From<(f64, f64, f64, f64)> for Color {
    fn from((r, g, b, a): (f64, f64, f64, f64)) -> Self {
        Self::rgba(r, g, b, a)
    }
}

fn named_color(name: &str) -> Option<u32> {
    let hex = match name {
        // matplotlib's single letter colors
        "b" => 0x0000ff,
        "g" => 0x008000,
        "r" => 0xff0000,
        "c" => 0x00bfbf,
        "m" => 0xbf00bf,
        "y" => 0xbfbf00,
        "k" => 0x000000,
        "w" => 0xffffff,
        // Tableau colors
        "tab:blue" => 0x1f77b4,
        "tab:orange" => 0xff7f0e,
        "tab:green" => 0x2ca02c,
        "tab:red" => 0xd62728,
        "tab:purple" => 0x9467bd,
        "tab:brown" => 0x8c564b,
        "tab:pink" => 0xe377c2,
        "tab:gray" | "tab:grey" => 0x7f7f7f,
        "tab:olive" => 0xbcbd22,
        "tab:cyan" => 0x17becf,
        // Common CSS colors
        "black" => 0x000000,
        "white" => 0xffffff,
        "red" => 0xff0000,
        "green" => 0x008000,
        "blue" => 0x0000ff,
        "yellow" => 0xffff00,
        "cyan" | "aqua" => 0x00ffff,
        "magenta" | "fuchsia" => 0xff00ff,
        "gray" | "grey" => 0x808080,
        "darkgray" | "darkgrey" => 0xa9a9a9,
        "lightgray" | "lightgrey" => 0xd3d3d3,
        "silver" => 0xc0c0c0,
        "orange" => 0xffa500,
        "purple" => 0x800080,
        "brown" => 0xa52a2a,
        "pink" => 0xffc0cb,
        "olive" => 0x808000,
        "navy" => 0x000080,
        "teal" => 0x008080,
        "maroon" => 0x800000,
        "lime" => 0x00ff00,
        "gold" => 0xffd700,
        "indigo" => 0x4b0082,
        "violet" => 0xee82ee,
        "crimson" => 0xdc143c,
        "coral" => 0xff7f50,
        "salmon" => 0xfa8072,
        "tomato" => 0xff6347,
        "orchid" => 0xda70d6,
        "turquoise" => 0x40e0d0,
        "skyblue" => 0x87ceeb,
        "steelblue" => 0x4682b4,
        "royalblue" => 0x4169e1,
        "darkblue" => 0x00008b,
        "darkred" => 0x8b0000,
        "darkgreen" => 0x006400,
        "darkorange" => 0xff8c00,
        "forestgreen" => 0x228b22,
        "seagreen" => 0x2e8b57,
        "khaki" => 0xf0e68c,
        "beige" => 0xf5f5dc,
        "ivory" => 0xfffff0,
        "lavender" => 0xe6e6fa,
        "tan" => 0xd2b48c,
        "chocolate" => 0xd2691e,
        "sienna" => 0xa0522d,
        "slategray" | "slategrey" => 0x708090,
        "whitesmoke" => 0xf5f5f5,
        "gainsboro" => 0xdcdcdc,
        _ => return None,
    };
    Some(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_colors_as_tikz() {
        let red = Color::parse("red").unwrap();
        let blue = Color::parse("blue").unwrap();
        assert_eq!(Color::parse("red!100").unwrap(), red);
        assert_eq!(Color::parse("red!0").unwrap(), Color::WHITE);
        assert_eq!(Color::parse("red!25!blue").unwrap(), blue.mix(red, 0.25));
        assert_eq!(
            Color::parse("red!50!blue!50").unwrap(),
            Color::WHITE.mix(blue.mix(red, 0.5), 0.5)
        );
        assert!(Color::parse("red!").is_err());
        assert!(Color::parse("red!150").is_err());
        assert!(Color::parse("red!x!blue").is_err());
    }

    #[test]
    fn parses_hex_forms() {
        assert_eq!(Color::parse("#fff").unwrap(), Color::WHITE);
        assert_eq!(Color::parse("#000000").unwrap(), Color::BLACK);
        assert_eq!(Color::parse("#ff000080").unwrap().to_string(), "#ff000080");
        assert_eq!(Color::parse("#39f").unwrap().to_hex_rgb(), "#3399ff");
    }

    #[test]
    fn parses_names_cycle_and_gray() {
        assert_eq!(Color::parse("Red").unwrap().to_hex_rgb(), "#ff0000");
        assert_eq!(Color::parse("C1").unwrap(), TAB10[1]);
        assert_eq!(Color::parse("0.5").unwrap().to_hex_rgb(), "#808080");
        assert!(Color::parse("none").unwrap().is_transparent());
    }

    #[test]
    fn rejects_invalid() {
        assert!(Color::parse("#12").is_err());
        assert!(Color::parse("notacolor").is_err());
        assert!(Color::parse("1.5").is_err());
    }
}
