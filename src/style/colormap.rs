use std::str::FromStr;

use super::Color;
use crate::error::{Error, Result};
use crate::transform::{Interval, Scale};

/// matplotlib's colormaps that sakz provides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinColormap {
    Viridis,
    Plasma,
    Inferno,
    Magma,
    Cividis,
    Gray,
    Greys,
    Coolwarm,
    RdBu,
    Jet,
    Hot,
}

impl BuiltinColormap {
    pub const ALL: [BuiltinColormap; 11] = [
        BuiltinColormap::Viridis,
        BuiltinColormap::Plasma,
        BuiltinColormap::Inferno,
        BuiltinColormap::Magma,
        BuiltinColormap::Cividis,
        BuiltinColormap::Gray,
        BuiltinColormap::Greys,
        BuiltinColormap::Coolwarm,
        BuiltinColormap::RdBu,
        BuiltinColormap::Jet,
        BuiltinColormap::Hot,
    ];

    /// The name matplotlib uses.
    pub fn name(&self) -> &'static str {
        match self {
            BuiltinColormap::Viridis => "viridis",
            BuiltinColormap::Plasma => "plasma",
            BuiltinColormap::Inferno => "inferno",
            BuiltinColormap::Magma => "magma",
            BuiltinColormap::Cividis => "cividis",
            BuiltinColormap::Gray => "gray",
            BuiltinColormap::Greys => "Greys",
            BuiltinColormap::Coolwarm => "coolwarm",
            BuiltinColormap::RdBu => "RdBu",
            BuiltinColormap::Jet => "jet",
            BuiltinColormap::Hot => "hot",
        }
    }

    /// Evenly spaced colors of the colormap, as `0xRRGGBB`.
    fn colors(&self) -> &'static [u32] {
        match self {
            BuiltinColormap::Viridis => &[
                0x440154, 0x482878, 0x3e4989, 0x31688e, 0x26828e, 0x1f9e89, 0x35b779, 0x6ece58,
                0xb5de2b, 0xfde725,
            ],
            BuiltinColormap::Plasma => &[
                0x0d0887, 0x46039f, 0x7201a8, 0x9c179e, 0xbd3786, 0xd8576b, 0xed7953, 0xfb9f3a,
                0xfdca26, 0xf0f921,
            ],
            BuiltinColormap::Inferno => &[
                0x000004, 0x1b0c41, 0x4a0c6b, 0x781c6d, 0xa52c60, 0xcf4446, 0xed6925, 0xfb9b06,
                0xf7d13d, 0xfcffa4,
            ],
            BuiltinColormap::Magma => &[
                0x000004, 0x180f3d, 0x440f76, 0x721f81, 0x9e2f7f, 0xcd4071, 0xf1605d, 0xfd9668,
                0xfeca8d, 0xfcfdbf,
            ],
            BuiltinColormap::Cividis => &[
                0x00224e, 0x123570, 0x3b496c, 0x575d6d, 0x707173, 0x8a8678, 0xa59c74, 0xc3b369,
                0xe1cc55, 0xfee838,
            ],
            BuiltinColormap::Gray => &[0x000000, 0xffffff],
            BuiltinColormap::Greys => &[0xffffff, 0x000000],
            BuiltinColormap::Coolwarm => &[
                0x3b4cc0, 0x6788ee, 0x9abbff, 0xc9d7f0, 0xedd1c2, 0xf7a889, 0xe26952, 0xb40426,
            ],
            BuiltinColormap::RdBu => &[
                0x67001f, 0xb2182b, 0xd6604d, 0xf4a582, 0xfddbc7, 0xf7f7f7, 0xd1e5f0, 0x92c5de,
                0x4393c3, 0x2166ac, 0x053061,
            ],
            BuiltinColormap::Jet => &[
                0x000080, 0x0000ff, 0x0080ff, 0x00ffff, 0x80ff80, 0xffff00, 0xff8000, 0xff0000,
                0x800000,
            ],
            BuiltinColormap::Hot => &[0x0b0000, 0xff0000, 0xffff00, 0xffffff],
        }
    }
}

impl FromStr for BuiltinColormap {
    type Err = Error;

    /// Parse a matplotlib colormap name, such as `"viridis"`.
    fn from_str(s: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|cmap| cmap.name() == s)
            .ok_or_else(|| {
                let names: Vec<&str> = Self::ALL.iter().map(|c| c.name()).collect();
                Error::InvalidArgument(format!(
                    "'{s}' is not a known colormap; use one of {}",
                    names.join(", ")
                ))
            })
    }
}

/// Maps numbers in `0.0..=1.0` to colors, by interpolating between evenly
/// spaced colors.
#[derive(Clone, Debug, PartialEq)]
pub struct Colormap {
    name: String,
    colors: Vec<Color>,
}

impl From<BuiltinColormap> for Colormap {
    fn from(cmap: BuiltinColormap) -> Self {
        Self {
            name: cmap.name().to_string(),
            colors: cmap.colors().iter().map(|h| Color::from_hex(*h)).collect(),
        }
    }
}

impl Colormap {
    /// One of matplotlib's colormaps, by name, such as `"viridis"`, or
    /// reversed with a `_r` suffix, such as `"RdBu_r"`.
    pub fn named(name: &str) -> Result<Self> {
        match name.strip_suffix("_r") {
            Some(base) => Ok(Self::from(base.parse::<BuiltinColormap>()?).reversed()),
            None => Ok(Self::from(name.parse::<BuiltinColormap>()?)),
        }
    }

    /// The same colormap running the other way, named with a `_r` suffix.
    pub fn reversed(mut self) -> Self {
        self.colors.reverse();
        self.name = match self.name.strip_suffix("_r") {
            Some(base) => base.to_string(),
            None => format!("{}_r", self.name),
        };
        self
    }

    /// A colormap through the given colors, evenly spaced.
    ///
    /// # Panics
    ///
    /// Panics if `colors` is empty.
    pub fn from_colors(name: impl Into<String>, colors: Vec<Color>) -> Self {
        assert!(!colors.is_empty(), "a colormap needs at least one color");
        Self {
            name: name.into(),
            colors,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The color at `t`, clipped to `0.0..=1.0`.
    pub fn at(&self, t: f64) -> Color {
        let last = self.colors.len() - 1;
        if last == 0 || t.is_nan() {
            return self.colors[0];
        }
        let position = t.clamp(0.0, 1.0) * last as f64;
        let i = (position.floor() as usize).min(last - 1);
        self.colors[i].lerp(self.colors[i + 1], position - i as f64)
    }
}

impl Default for Colormap {
    fn default() -> Self {
        Self::from(BuiltinColormap::Viridis)
    }
}

impl FromStr for Colormap {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::named(s)
    }
}

/// Converts a colormap name.
///
/// # Panics
///
/// Panics if the name is unknown. Use [`Colormap::named`] to handle the
/// error instead.
impl From<&str> for Colormap {
    fn from(name: &str) -> Self {
        Self::named(name).unwrap_or_else(|err| panic!("{err}"))
    }
}

/// How values are mapped to `0.0..=1.0` before looking up their color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Norm {
    #[default]
    Linear,
    /// Logarithmic; values `<= 0` have no color.
    Log,
}

impl FromStr for Norm {
    type Err = Error;

    /// Parse a matplotlib norm name: `"linear"` or `"log"`.
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "linear" => Ok(Norm::Linear),
            "log" => Ok(Norm::Log),
            _ => Err(Error::InvalidArgument(format!(
                "'{s}' is not a valid norm; use 'linear' or 'log'"
            ))),
        }
    }
}

impl Norm {
    pub(crate) fn scale(&self) -> Scale {
        match self {
            Norm::Linear => Scale::Linear,
            Norm::Log => Scale::Log,
        }
    }
}

/// How an artist colors its points by value: shared with the colorbar.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorMapping {
    pub cmap: Colormap,
    pub norm: Norm,
    /// The values mapped to the two ends of the colormap.
    pub range: Interval,
}

impl ColorMapping {
    /// The color of `value`, or `None` if it cannot be mapped, such as NaN.
    pub fn color(&self, value: f64) -> Option<Color> {
        let scale = self.norm.scale();
        if !scale.is_valid(value) {
            return None;
        }
        let (lo, hi) = (scale.forward(self.range.0), scale.forward(self.range.1));
        let t = if hi == lo {
            0.5
        } else {
            (scale.forward(value) - lo) / (hi - lo)
        };
        Some(self.cmap.at(t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_and_clips() {
        let cmap = Colormap::named("gray").unwrap();
        assert_eq!(cmap.at(0.5).to_hex_rgb(), "#808080");
        assert_eq!(cmap.at(-1.0), Color::BLACK);
        assert_eq!(cmap.at(2.0), Color::WHITE);
    }

    #[test]
    fn reverses_with_suffix() {
        let cmap = Colormap::named("viridis_r").unwrap();
        assert_eq!(cmap.name(), "viridis_r");
        assert_eq!(cmap.at(0.0).to_hex_rgb(), "#fde725");
        assert_eq!(cmap.reversed().name(), "viridis");
        assert!(Colormap::named("nope").is_err());
    }

    #[test]
    fn maps_values_with_norm() {
        let mapping = ColorMapping {
            cmap: Colormap::named("gray").unwrap(),
            norm: Norm::Log,
            range: (1.0, 100.0),
        };
        assert_eq!(mapping.color(10.0).unwrap().to_hex_rgb(), "#808080");
        assert_eq!(mapping.color(-1.0), None);
    }
}
