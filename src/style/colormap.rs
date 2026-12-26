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
            .find(|colormap| colormap.name() == s)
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
    fn from(colormap: BuiltinColormap) -> Self {
        Self {
            name: colormap.name().to_string(),
            colors: colormap
                .colors()
                .iter()
                .map(|h| Color::from_hex(*h))
                .collect(),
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
        self.colors[i].mix(self.colors[i + 1], position - i as f64)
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

/// How an artist colors its points by value: shared with the colorbar.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorMapping {
    pub colormap: Colormap,
    /// How values are spread over the colormap: evenly, or evenly in their
    /// logarithm, where values `<= 0` have no color.
    pub scale: Scale,
    /// The values mapped to the two ends of the colormap.
    pub range: Interval,
}

impl ColorMapping {
    /// A mapping of `values` through `colormap` on `scale`, from the lowest
    /// value to the highest, unless `range` sets either end.
    pub(crate) fn new(
        colormap: Colormap,
        scale: Scale,
        values: impl Iterator<Item = f64>,
        range: (Option<f64>, Option<f64>),
    ) -> Self {
        let (lo, hi) = values
            .filter(|v| scale.is_valid(*v))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            });
        let (lo, hi) = match (lo <= hi, scale) {
            (true, _) => (lo, hi),
            (false, Scale::Linear) => (0.0, 1.0),
            (false, Scale::Log) => (1.0, 10.0),
        };
        Self {
            colormap,
            scale,
            range: (range.0.unwrap_or(lo), range.1.unwrap_or(hi)),
        }
    }

    /// The color of `value`, or `None` if it cannot be mapped, such as NaN.
    pub fn color(&self, value: f64) -> Option<Color> {
        Some(self.colormap.at(self.position(value)?))
    }

    /// Where `value` falls on the colormap, from 0 at the start of the range
    /// to 1 at its end, or `None` if it cannot be mapped, such as NaN.
    pub(crate) fn position(&self, value: f64) -> Option<f64> {
        let scale = self.scale;
        if !scale.is_valid(value) {
            return None;
        }
        let (lo, hi) = (scale.forward(self.range.0), scale.forward(self.range.1));
        Some(if hi == lo {
            0.5
        } else {
            (scale.forward(value) - lo) / (hi - lo)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_and_clips() {
        let colormap = Colormap::named("gray").unwrap();
        assert_eq!(colormap.at(0.5).to_hex_rgb(), "#808080");
        assert_eq!(colormap.at(-1.0), Color::BLACK);
        assert_eq!(colormap.at(2.0), Color::WHITE);
    }

    #[test]
    fn reverses_with_suffix() {
        let colormap = Colormap::named("viridis_r").unwrap();
        assert_eq!(colormap.name(), "viridis_r");
        assert_eq!(colormap.at(0.0).to_hex_rgb(), "#fde725");
        assert_eq!(colormap.reversed().name(), "viridis");
        assert!(Colormap::named("nope").is_err());
    }

    #[test]
    fn maps_values_on_a_log_scale() {
        let mapping = ColorMapping {
            colormap: Colormap::named("gray").unwrap(),
            scale: Scale::Log,
            range: (1.0, 100.0),
        };
        assert_eq!(mapping.color(10.0).unwrap().to_hex_rgb(), "#808080");
        assert_eq!(mapping.color(-1.0), None);
    }
}
