//! Visual properties shared by artists: colors, markers and colormaps.

pub mod color;
pub mod colormap;
pub mod line;
pub mod marker;

pub use color::{Color, TAB10};
pub use colormap::{BuiltinColormap, ColorMapping, Colormap};
pub use line::{Dash, LineFormat, LineStyle, Steps};
pub use marker::Marker;
